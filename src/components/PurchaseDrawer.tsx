import { Ban, FileText, Printer } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "../api";
import { useApp } from "../context";
import { dateTime, fullName, landLabel, lb, money, MONTH_NAMES, rootTypeLabel, weight } from "../format";
import { exportFile, printReceipt } from "../platform";
import type { Purchase, Receipt } from "../types";
import { Findings } from "./Findings";
import { ReceiptPrint } from "./ReceiptView";
import { Banner, Button, Drawer, Field, Pill, Textarea, useToast } from "./ui";

export function PurchaseDrawer({ id, onClose, onChanged }: { id: number; onClose: () => void; onChanged: () => void }) {
  const { navigate } = useApp();
  const toast = useToast();
  const [p, setP] = useState<Purchase | null>(null);
  const [receipt, setReceipt] = useState<Receipt | null>(null);
  const [voiding, setVoiding] = useState(false);
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void call<Purchase>("purchase_get", { id }).then(setP);
    void call<Receipt>("receipt_get", { id }).then(setReceipt);
  }, [id]);

  async function doVoid() {
    setError(null);
    try {
      const v = await call<Purchase>("purchase_void", { id, reason });
      setP(v);
      setVoiding(false);
      toast(`${v.serial} voided`);
      onChanged();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }

  if (!p) return null;
  const rows: [string, React.ReactNode][] = [
    ["Purchased", dateTime(p.purchased_at)],
    ["Seller", <button className="btn ghost sm" style={{ padding: 0, height: "auto" }} onClick={() => navigate("diggers", { digger: p.digger_id })}>{fullName(p.digger)}</button>],
    ["Photo ID", p.digger.id_number ? `${p.digger.id_state ?? ""} ${p.digger.id_number}` : "—"],
    ["Address", [p.digger.street, p.digger.city, p.digger.state, p.digger.zip].filter(Boolean).join(", ") || "—"],
    ["Dug in", `${p.harvest_county ? `${p.harvest_county} County, ` : ""}${p.harvest_state} · ${p.harvest_month ? `${MONTH_NAMES[p.harvest_month - 1]} ` : ""}${p.harvest_year}`],
    ["Land", `${landLabel[p.land_kind]}${p.permission_summary ? ` — ${p.permission_summary}` : ""}`],
    ["Roots", `${p.condition === "green" ? "Green" : "Dry"} · ${rootTypeLabel[p.root_type]}`],
    ["Weight", `${lb(p.weight_mg)} · ${weight(p.weight_mg, "g")}`],
    ["Scale", p.weight_source === "scale" ? <span className="mono small">{p.scale_raw}</span> : "Typed by hand"],
    ["Price", p.price_per_lb_cents ? `${money(p.price_per_lb_cents)} / lb` : "—"],
    ["Paid", <strong>{money(p.total_cents)}</strong>],
    ["Origin cert.", p.origin_certificate ?? "—"],
    ["Batch", p.batch_number ?? "Not batched"],
    ["Rules", `${p.dealer_state} v${p.rules_version}`],
    ["Verification", <span className="mono">{p.verification_code}</span>],
  ];
  return (
    <Drawer
      title={<span className="mono">{p.serial}</span>}
      subtitle={`${fullName(p.digger)} · ${dateTime(p.purchased_at)}`}
      onClose={onClose}
      footer={
        <>
          {!p.voided && (
            <Button variant="ghost" icon={<Ban size={15} />} onClick={() => setVoiding(true)}>
              Void
            </Button>
          )}
          <div className="grow" />
          {receipt && (
            <Button icon={<Printer size={15} />} onClick={() => void printReceipt()}>
              Receipt
            </Button>
          )}
          <Button variant="primary" icon={<FileText size={15} />} onClick={() => void exportFile("purchase_form_pdf", { id: p.id }, `purchase-${p.serial}.pdf`, true)}>
            Purchase form
          </Button>
        </>
      }
    >
      <div className="row wrap">
        <Pill tone={p.condition === "green" ? "green" : "dry"}>{p.condition === "green" ? "Green" : "Dry"}</Pill>
        {p.voided ? <Pill tone="bad">Void</Pill> : <Pill tone="ok">Recorded</Pill>}
        {p.overrides.length > 0 && <Pill tone="warn">{p.overrides.length} override{p.overrides.length > 1 ? "s" : ""}</Pill>}
        {p.batch_number && <Pill tone="outline">{p.batch_number}</Pill>}
      </div>
      {p.voided && <Banner tone="bad" title="This record is void">{p.void_reason} ({dateTime(p.voided_at)})</Banner>}
      <dl className="kv">
        {rows.map(([k, v]) => (
          <div key={k} style={{ display: "contents" }}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
      {p.notes && <Banner tone="info" title="Notes">{p.notes}</Banner>}
      {p.findings.length > 0 && (
        <div className="stack">
          <div className="section-title">Checks at the time of purchase</div>
          <Findings findings={p.findings} overrides={p.overrides} readOnly />
        </div>
      )}
      {voiding && (
        <div className="card pad stack" style={{ borderColor: "#f0c6c1" }}>
          <strong>Void {p.serial}?</strong>
          <p className="small muted">The record stays in the ledger, marked void, for the state's retention period. It leaves its batch and drops out of totals.</p>
          <Field label="Reason">
            <Textarea autoFocus value={reason} onChange={(e) => setReason(e.target.value)} placeholder="e.g. Keyed the wrong digger; re-entered as the next form" />
          </Field>
          {error && <Banner tone="bad">{error}</Banner>}
          <div className="row">
            <Button onClick={() => setVoiding(false)}>Keep it</Button>
            <Button variant="danger" disabled={reason.trim().length < 5} onClick={doVoid}>
              Void record
            </Button>
          </div>
        </div>
      )}
      {receipt && <ReceiptPrint r={receipt} />}
    </Drawer>
  );
}
