import { Plus, Receipt as ReceiptIcon } from "lucide-react";
import { useState } from "react";
import { call } from "../api";
import { Page } from "../components/Page";
import { Banner, Button, Check, Empty, Field, Input, Modal, Pill, Select, Stat, useToast } from "../components/ui";
import { useApp } from "../context";
import { date, lb, money, parseMoney, toMg } from "../format";
import { useCall } from "../hooks";
import type { Batch, Sale } from "../types";

export default function Sales() {
  const { season, nav, tick, bump } = useApp();
  const [open, setOpen] = useState(!!nav.params.batch);
  const { data } = useCall<Sale[]>("sales_list", { season: season?.season }, [season?.season, tick]);
  const sales = data ?? [];
  const sold = sales.reduce((a, s) => a + s.weight_mg, 0);
  const exported = sales.filter((s) => s.export).reduce((a, s) => a + s.weight_mg, 0);
  const revenue = sales.reduce((a, s) => a + (s.total_cents ?? 0), 0);
  return (
    <Page
      title="Sales"
      subtitle="Certified roots sold to other dealers and exporters"
      actions={
        <Button variant="primary" icon={<Plus size={16} />} onClick={() => setOpen(true)}>
          Record sale
        </Button>
      }
    >
      <div className="stack loose">
        <div className="grid3">
          <Stat k="Sold this season" v={lb(sold, 2)} s={`${sales.length} sale(s)`} />
          <Stat k="Exported" v={lb(exported, 2)} s="out of state or abroad" />
          <Stat k="Revenue" v={money(revenue)} />
        </div>
        <div className="card">
          {sales.length === 0 ? (
            <Empty icon={<ReceiptIcon size={22} />} title="No sales recorded">
              Record a sale once a batch is certified; the certificate number is filled in for you.
            </Empty>
          ) : (
            <table className="tbl">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Buyer</th>
                  <th>License</th>
                  <th>Batch</th>
                  <th>Certificate</th>
                  <th>Roots</th>
                  <th className="num">Weight</th>
                  <th className="num">Amount</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {sales.map((s) => (
                  <tr key={s.id}>
                    <td>{date(s.sold_on)}</td>
                    <td>
                      <strong>{s.buyer_name}</strong>
                      {s.buyer_state && <span className="muted"> · {s.buyer_state}</span>}
                    </td>
                    <td className="mono small">{s.buyer_license ?? "—"}</td>
                    <td>{s.batch_number ?? "—"}</td>
                    <td className="mono small">{s.certificate_no ?? "—"}</td>
                    <td>
                      <Pill tone={s.condition === "green" ? "green" : "dry"}>{s.condition === "green" ? "Green" : "Dry"}</Pill>
                    </td>
                    <td className="num">{lb(s.weight_mg)}</td>
                    <td className="num">{money(s.total_cents)}</td>
                    <td>{s.export && <Pill tone="info">Export</Pill>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
      {open && (
        <SaleModal
          batchId={nav.params.batch as number | undefined}
          onClose={() => setOpen(false)}
          onSaved={() => {
            setOpen(false);
            bump();
          }}
        />
      )}
    </Page>
  );
}

function SaleModal({ batchId, onClose, onSaved }: { batchId?: number; onClose: () => void; onSaved: () => void }) {
  const { season } = useApp();
  const toast = useToast();
  const { data: batches } = useCall<Batch[]>("batches_list", {}, []);
  const certified = (batches ?? []).filter((b) => b.status === "certified");
  const [s, setS] = useState({ batch_id: batchId ?? null as number | null, buyer_name: "", buyer_license: "", buyer_state: "", weight: "", total: "", export: false, sold_on: season?.today ?? "", notes: "" });
  const [error, setError] = useState<string | null>(null);
  const set = <K extends keyof typeof s>(k: K, v: (typeof s)[K]) => setS((x) => ({ ...x, [k]: v }));
  const batch = certified.find((b) => b.id === s.batch_id);
  const left = batch ? (batch.certified_weight_mg ?? 0) - batch.stats.sold_mg : null;
  async function save() {
    setError(null);
    try {
      await call("sale_create", {
        sale: { sold_on: s.sold_on || null, buyer_name: s.buyer_name, buyer_license: s.buyer_license || null, buyer_state: s.buyer_state || null, batch_id: s.batch_id, condition: batch?.certify_as ?? "dry", weight_mg: toMg(Number(s.weight) || 0, "lb"), total_cents: parseMoney(s.total), export: s.export, notes: s.notes || null },
      });
      toast("Sale recorded");
      onSaved();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <Modal
      title="Record a sale"
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!s.buyer_name.trim() || !(Number(s.weight) > 0)} onClick={save}>
            Save sale
          </Button>
        </>
      }
    >
      <div className="grid2">
        <Field label="From certified batch" className="span2" hint={left != null ? `${lb(left, 3)} left to sell` : "Uncertified roots may not leave the state."}>
          <Select value={s.batch_id ?? ""} onChange={(e) => set("batch_id", e.target.value ? Number(e.target.value) : null)}>
            <option value="">No batch (in-state sale)</option>
            {certified.map((b) => (
              <option key={b.id} value={b.id}>
                {b.number} · {b.certificate_no}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="Buyer" className="span2">
          <Input autoFocus value={s.buyer_name} onChange={(e) => set("buyer_name", e.target.value)} />
        </Field>
        <Field label="Buyer's license no.">
          <Input value={s.buyer_license} onChange={(e) => set("buyer_license", e.target.value)} />
        </Field>
        <Field label="Buyer's state">
          <Input maxLength={2} value={s.buyer_state} onChange={(e) => set("buyer_state", e.target.value.toUpperCase())} />
        </Field>
        <Field label="Weight (lb)">
          <Input inputMode="decimal" value={s.weight} onChange={(e) => set("weight", e.target.value)} />
        </Field>
        <Field label="Amount received">
          <Input inputMode="decimal" value={s.total} onChange={(e) => set("total", e.target.value)} placeholder="$" />
        </Field>
        <Field label="Date">
          <Input type="date" value={s.sold_on} onChange={(e) => set("sold_on", e.target.value)} />
        </Field>
        <div className="field" style={{ justifyContent: "flex-end" }}>
          <Check checked={s.export} onChange={(v) => set("export", v)}>
            Leaving the state / export
          </Check>
        </div>
        {error && (
          <div className="span2">
            <Banner tone="bad">{error}</Banner>
          </div>
        )}
      </div>
    </Modal>
  );
}
