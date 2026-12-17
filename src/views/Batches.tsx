import { ArrowLeft, BadgeCheck, Boxes, Download, FileText, Lock, Plus, Receipt as ReceiptIcon, Scale, Unlock } from "lucide-react";
import { useState } from "react";
import { call } from "../api";
import { Page } from "../components/Page";
import { Banner, Button, Card, Empty, Field, Input, Modal, Pill, Seg, Stat, useToast } from "../components/ui";
import { useApp } from "../context";
import { date, fromMg, lb, money, seasonLabel, shortDate, toMg } from "../format";
import { useCall } from "../hooks";
import { exportFile } from "../platform";
import type { Batch, BatchDetail, BatchStatus, Condition } from "../types";

const STATUS: Record<BatchStatus, { label: string; tone: "ok" | "warn" | "info" | "outline" }> = {
  open: { label: "Open", tone: "info" },
  sealed: { label: "Sealed", tone: "warn" },
  certified: { label: "Certified", tone: "ok" },
  weight_receipt: { label: "Weight receipt", tone: "outline" },
};

export default function Batches() {
  const { nav, navigate, season, tick, bump } = useApp();
  const [creating, setCreating] = useState(false);
  const { data } = useCall<Batch[]>("batches_list", { season: season?.season }, [season?.season, tick]);
  const id = nav.params.batch as number | undefined;
  if (id) return <BatchView id={id} onBack={() => navigate("batches")} />;
  const batches = data ?? [];
  const certified = batches.filter((b) => b.status === "certified").reduce((a, b) => a + (b.certified_weight_mg ?? 0), 0);

  return (
    <Page
      title="Certification"
      subtitle={`Batches for season ${season ? seasonLabel(season.season) : ""} · ${lb(certified, 2)} certified`}
      actions={
        <Button variant="primary" icon={<Plus size={16} />} onClick={() => setCreating(true)}>
          New batch
        </Button>
      }
    >
      <div className="stack loose">
        <Banner tone="info" title="How batches work">
          Group purchases into a batch, dry the green roots, record the dried weight, then take the batch (and its packet) to your {season?.state_name} certification appointment. Sangbook tracks the green-to-dry ratio against the state's typical {season?.drying_ratio}:1.
        </Banner>
        {batches.length === 0 ? (
          <div className="card">
            <Empty icon={<Boxes size={22} />} title="No batches yet" action={<Button variant="primary" onClick={() => setCreating(true)}>Start a batch</Button>}>
              Purchases waiting for certification can be grouped here.
            </Empty>
          </div>
        ) : (
          <div className="batch-cards">
            {batches.map((b) => (
              <div key={b.id} className="card pad batch-card stack tight" onClick={() => navigate("batches", { batch: b.id })} role="button" tabIndex={0}>
                <div className="row between">
                  <span className="num">{b.number}</span>
                  <Pill tone={STATUS[b.status].tone}>{STATUS[b.status].label}</Pill>
                </div>
                <div className="muted small">
                  {b.label ?? `Certify as ${b.certify_as}`} · {b.stats.purchases} purchases · {b.stats.diggers} diggers
                </div>
                <Flow b={b} />
                <div className="grid3" style={{ gap: 8, marginTop: 4 }}>
                  <div className="small"><div className="muted">Green in</div><strong>{lb(b.stats.green_mg, 2)}</strong></div>
                  <div className="small"><div className="muted">Dry in</div><strong>{lb(b.stats.dry_mg, 2)}</strong></div>
                  <div className="small"><div className="muted">{b.status === "certified" ? "Certified" : "Expected dry"}</div><strong>{lb(b.certified_weight_mg ?? b.dried_weight_mg ?? b.stats.expected_dry_mg, 2)}</strong></div>
                </div>
                {b.certificate_no && <div className="small">Certificate <span className="mono">{b.certificate_no}</span> · {date(b.certified_on)}</div>}
              </div>
            ))}
          </div>
        )}
      </div>
      {creating && (
        <NewBatch
          onClose={() => setCreating(false)}
          onCreated={(b) => {
            setCreating(false);
            bump();
            navigate("batches", { batch: b.id });
          }}
        />
      )}
    </Page>
  );
}

function Flow({ b }: { b: Batch }) {
  const hasGreen = b.stats.green_mg > 0;
  const steps: [string, boolean][] = [
    ["Collecting", true],
    ["Sealed", b.status !== "open"],
    [hasGreen ? "Dried" : "Weighed", b.dried_weight_mg != null || b.status === "certified"],
    [b.status === "weight_receipt" ? "Receipted" : "Certified", b.status === "certified" || b.status === "weight_receipt"],
  ];
  const cur = steps.findIndex(([, done]) => !done);
  return (
    <div className="flow" aria-label="Batch progress">
      {steps.map(([label, done], i) => (
        <div key={label} className={`stp ${done ? "done" : ""} ${i === cur ? "cur" : ""}`}>
          {label}
        </div>
      ))}
    </div>
  );
}

function NewBatch({ onClose, onCreated }: { onClose: () => void; onCreated: (b: Batch) => void }) {
  const [as, setAs] = useState<Condition>("dry");
  const [label, setLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  return (
    <Modal
      title="New certification batch"
      subtitle="Numbers follow your state and season, e.g. KY-2026-B04."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            onClick={async () => {
              try {
                onCreated(await call<Batch>("batch_create", { certify_as: as, label: label || null }));
              } catch (e) {
                setError(e instanceof Error ? e.message : String(e));
              }
            }}
          >
            Create batch
          </Button>
        </>
      }
    >
      <div className="stack">
        <Field label="Certify the lot as">
          <Seg value={as} onChange={setAs} options={[{ value: "dry", label: "Dry (green roots dried first)" }, { value: "green", label: "Green" }]} />
        </Field>
        <Field label="Label (optional)">
          <Input autoFocus value={label} onChange={(e) => setLabel(e.target.value)} placeholder="e.g. November dry" />
        </Field>
        {error && <Banner tone="bad">{error}</Banner>}
      </div>
    </Modal>
  );
}

function BatchView({ id, onBack }: { id: number; onBack: () => void }) {
  const { bump, navigate } = useApp();
  const toast = useToast();
  const { data, reload } = useCall<BatchDetail>("batch_get", { id }, [id]);
  const [picked, setPicked] = useState<number[]>([]);
  const [modal, setModal] = useState<"dry" | "cert" | "receipt" | null>(null);
  const [error, setError] = useState<string | null>(null);
  if (!data) return <Page title="Batch">{null}</Page>;
  const b = data.batch;
  const s = b.stats;
  const open = b.status === "open";

  async function act(cmd: string, args: Record<string, unknown> = {}, msg?: string) {
    setError(null);
    try {
      await call(cmd, { id, ...args });
      if (msg) toast(msg);
      setPicked([]);
      setModal(null);
      await reload();
      bump();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  return (
    <Page
      title={
        <span className="row">
          <button className="icon-btn" onClick={onBack} aria-label="Back to batches">
            <ArrowLeft size={20} />
          </button>
          {b.number}
          <Pill tone={STATUS[b.status].tone}>{STATUS[b.status].label}</Pill>
        </span>
      }
      subtitle={`${b.label ?? ""}${b.label ? " · " : ""}certify as ${b.certify_as} · ${s.counties.join(", ") || "no purchases yet"}`}
      actions={
        <>
          <Button icon={<Download size={16} />} onClick={() => void exportFile("batch_packet_csv", { id }, `certification-packet-${b.number}.csv`)}>
            CSV
          </Button>
          <Button variant="primary" icon={<FileText size={16} />} disabled={s.purchases === 0} onClick={() => void exportFile("batch_packet_pdf", { id }, `certification-packet-${b.number}.pdf`, true)}>
            Certification packet
          </Button>
        </>
      }
    >
      <div className="stack loose">
        {error && <Banner tone="bad">{error}</Banner>}
        <div className="card pad stack">
          <Flow b={b} />
          <div className="ratio" style={{ marginTop: 8 }}>
            <div className="box">
              <div className="k">Green bought</div>
              <div className="v">{lb(s.green_mg, 2)}</div>
            </div>
            <span className="op">÷ {data.drying_ratio} +</span>
            <div className="box">
              <div className="k">Dry bought</div>
              <div className="v">{lb(s.dry_mg, 2)}</div>
            </div>
            <span className="op">=</span>
            <div className="box" style={{ background: "var(--forest-50)" }}>
              <div className="k">Expected dry</div>
              <div className="v">{lb(s.expected_dry_mg, 2)}</div>
            </div>
          </div>
          <div className="grid4">
            <Stat k="Dried weight" v={b.dried_weight_mg != null ? lb(b.dried_weight_mg, 2) : "—"} s={b.dried_on ? `weighed ${date(b.dried_on)}` : "not recorded"} />
            <Stat k="Green : dry" v={s.observed_ratio ? `${s.observed_ratio.toFixed(2)} : 1` : "—"} s={s.variance_mg != null ? `${s.variance_mg >= 0 ? "+" : ""}${lb(s.variance_mg, 2)} vs expected` : `state typical ${data.drying_ratio} : 1`} />
            <Stat k="Certified" v={b.certified_weight_mg ? lb(b.certified_weight_mg, 2) : "—"} s={b.certificate_no ? <span className="mono">{b.certificate_no}</span> : data.certified_by ?? "—"} />
            <Stat k="Paid to diggers" v={money(s.paid_cents)} s={`${s.purchases} purchases · ${s.diggers} diggers`} />
          </div>
          <div className="row wrap">
            {open && (
              <Button icon={<Lock size={15} />} disabled={s.purchases === 0} onClick={() => act("batch_seal", {}, "Batch sealed")}>
                Seal batch
              </Button>
            )}
            {b.status === "sealed" && (
              <Button icon={<Unlock size={15} />} onClick={() => act("batch_reopen", {}, "Batch reopened")}>
                Reopen
              </Button>
            )}
            {b.status !== "certified" && (
              <>
                <Button icon={<Scale size={15} />} disabled={s.purchases === 0} onClick={() => setModal("dry")}>
                  {b.dried_weight_mg ? "Update dried weight" : "Record dried weight"}
                </Button>
                <Button variant="primary" icon={<BadgeCheck size={15} />} disabled={s.purchases === 0} onClick={() => setModal("cert")}>
                  Record certification
                </Button>
                <Button variant="ghost" icon={<ReceiptIcon size={15} />} disabled={s.purchases === 0} onClick={() => setModal("receipt")}>
                  Weight receipt
                </Button>
              </>
            )}
            {b.status === "certified" && (
              <Button variant="primary" onClick={() => navigate("sales", { batch: b.id })}>
                Record a sale from this batch
              </Button>
            )}
          </div>
          {data.submission && <p className="small muted">{data.submission}</p>}
        </div>

        {open && data.eligible.length > 0 && (
          <Card
            title={`Purchases not in a batch (${data.eligible.length})`}
            actions={
              <>
                <Button size="sm" variant="ghost" onClick={() => setPicked(picked.length === data.eligible.length ? [] : data.eligible.map((p) => p.id))}>
                  {picked.length === data.eligible.length ? "Clear" : "Select all"}
                </Button>
                <Button size="sm" variant="primary" disabled={picked.length === 0} onClick={() => act("batch_assign", { purchase_ids: picked }, `${picked.length} added to ${b.number}`)}>
                  Add {picked.length || ""} to batch
                </Button>
              </>
            }
            pad={false}
          >
            <div className="tbl-wrap" style={{ maxHeight: 300 }}>
              <PurchaseTable rows={data.eligible} picked={picked} onPick={(pid) => setPicked((x) => (x.includes(pid) ? x.filter((i) => i !== pid) : [...x, pid]))} />
            </div>
          </Card>
        )}

        <Card title={`In this batch (${data.purchases.length})`} pad={false}>
          {data.purchases.length === 0 ? (
            <Empty icon={<Boxes size={22} />} title="Empty batch">Add purchases from the list above.</Empty>
          ) : (
            <div className="tbl-wrap" style={{ maxHeight: 420 }}>
              <PurchaseTable rows={data.purchases} onRemove={open ? (pid) => act("batch_unassign", { purchase_ids: [pid] }) : undefined} />
            </div>
          )}
        </Card>
      </div>

      {modal === "dry" && <DriedModal batch={b} onClose={() => setModal(null)} onSave={(mg, on) => act("batch_drying", { dried_weight_mg: mg, dried_on: on }, "Dried weight recorded")} />}
      {modal === "cert" && <CertModal batch={b} onClose={() => setModal(null)} onSave={(args) => act("batch_certify", args, "Certification recorded")} />}
      {modal === "receipt" && <ReceiptModal onClose={() => setModal(null)} onSave={(args) => act("batch_weight_receipt", args, "Weight receipt recorded")} />}
    </Page>
  );
}

function PurchaseTable({ rows, picked, onPick, onRemove }: { rows: BatchDetail["purchases"]; picked?: number[]; onPick?: (id: number) => void; onRemove?: (id: number) => void }) {
  return (
    <table className="tbl">
      <thead>
        <tr>
          {onPick && <th style={{ width: 36 }} />}
          <th>Record</th>
          <th>Date</th>
          <th>Seller</th>
          <th>County</th>
          <th>Roots</th>
          <th className="num">Weight</th>
          <th className="num">Paid</th>
          {onRemove && <th />}
        </tr>
      </thead>
      <tbody>
        {rows.map((p) => (
          <tr key={p.id} className={onPick ? `clickable ${picked?.includes(p.id) ? "selected" : ""}` : undefined} onClick={onPick ? () => onPick(p.id) : undefined}>
            {onPick && (
              <td>
                <input type="checkbox" readOnly checked={picked?.includes(p.id) ?? false} aria-label={`Select ${p.serial}`} style={{ accentColor: "var(--forest-600)" }} />
              </td>
            )}
            <td className="mono">{p.serial}</td>
            <td>{shortDate(p.purchased_at)}</td>
            <td>
              {p.digger.first_name} {p.digger.last_name}
            </td>
            <td>{p.harvest_county}</td>
            <td>
              <Pill tone={p.condition === "green" ? "green" : "dry"}>{p.condition === "green" ? "Green" : "Dry"}</Pill>
            </td>
            <td className="num">{lb(p.weight_mg)}</td>
            <td className="num">{money(p.total_cents)}</td>
            {onRemove && (
              <td className="right">
                <Button size="sm" variant="ghost" onClick={() => onRemove(p.id)}>
                  Remove
                </Button>
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function DriedModal({ batch, onClose, onSave }: { batch: Batch; onClose: () => void; onSave: (mg: number, on: string) => void }) {
  const { season } = useApp();
  const [v, setV] = useState(batch.dried_weight_mg ? fromMg(batch.dried_weight_mg, "lb").toFixed(3) : fromMg(batch.stats.expected_dry_mg, "lb").toFixed(3));
  const [on, setOn] = useState(batch.dried_on ?? season?.today ?? "");
  const mg = toMg(Number(v) || 0, "lb");
  const ratio = mg > batch.stats.dry_mg && batch.stats.green_mg > 0 ? batch.stats.green_mg / (mg - batch.stats.dry_mg) : null;
  return (
    <Modal
      title="Dried weight"
      subtitle="Weigh the whole lot on your legal-for-trade scale once the green roots have dried."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={mg <= 0} onClick={() => onSave(mg, on)}>
            Save
          </Button>
        </>
      }
    >
      <div className="stack">
        <div className="grid2">
          <Field label="Dried weight (lb)">
            <Input className="lg" autoFocus inputMode="decimal" value={v} onChange={(e) => setV(e.target.value)} />
          </Field>
          <Field label="Weighed on">
            <Input type="date" value={on} onChange={(e) => setOn(e.target.value)} />
          </Field>
        </div>
        <p className="small muted">
          Expected {lb(batch.stats.expected_dry_mg, 2)} from {lb(batch.stats.green_mg, 2)} green and {lb(batch.stats.dry_mg, 2)} dry.
          {ratio && ` That is a ${ratio.toFixed(2)} : 1 green-to-dry ratio.`}
        </p>
      </div>
    </Modal>
  );
}

function CertModal({ batch, onClose, onSave }: { batch: Batch; onClose: () => void; onSave: (a: Record<string, unknown>) => void }) {
  const { season } = useApp();
  const [no, setNo] = useState("");
  const [on, setOn] = useState(season?.today ?? "");
  const [w, setW] = useState(fromMg(batch.dried_weight_mg ?? batch.stats.expected_dry_mg, "lb").toFixed(3));
  const [insp, setInsp] = useState("");
  return (
    <Modal
      title={`Certify ${batch.number}`}
      subtitle="Enter what the state inspector wrote on the certificate. The batch is locked afterwards."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!no.trim() || !(Number(w) > 0)} onClick={() => onSave({ certificate_no: no, certified_on: on, certified_weight_mg: toMg(Number(w), "lb"), inspector: insp || null })}>
            Record certification
          </Button>
        </>
      }
    >
      <div className="grid2">
        <Field label="Certificate number" className="span2">
          <Input className="mono" autoFocus value={no} onChange={(e) => setNo(e.target.value)} />
        </Field>
        <Field label="Certified weight (lb)">
          <Input inputMode="decimal" value={w} onChange={(e) => setW(e.target.value)} />
        </Field>
        <Field label="Date">
          <Input type="date" value={on} onChange={(e) => setOn(e.target.value)} />
        </Field>
        <Field label="Inspector" className="span2">
          <Input value={insp} onChange={(e) => setInsp(e.target.value)} />
        </Field>
      </div>
    </Modal>
  );
}

function ReceiptModal({ onClose, onSave }: { onClose: () => void; onSave: (a: Record<string, unknown>) => void }) {
  const { season } = useApp();
  const [no, setNo] = useState("");
  const [on, setOn] = useState(season?.today ?? "");
  return (
    <Modal
      title="State weight receipt"
      subtitle="For uncertified roots you still hold after the buying season closes."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!no.trim()} onClick={() => onSave({ receipt_no: no, on })}>
            Save
          </Button>
        </>
      }
    >
      <div className="grid2">
        <Field label="Receipt number">
          <Input className="mono" autoFocus value={no} onChange={(e) => setNo(e.target.value)} />
        </Field>
        <Field label="Date">
          <Input type="date" value={on} onChange={(e) => setOn(e.target.value)} />
        </Field>
      </div>
    </Modal>
  );
}
