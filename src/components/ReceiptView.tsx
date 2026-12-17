import { createPortal } from "react-dom";
import type { Receipt } from "../types";

export function ReceiptView({ r }: { r: Receipt }) {
  return (
    <div className="receipt" data-testid="receipt">
      {r.voided && <div className="void">VOID</div>}
      <div className="rh">
        <div className="dn">{r.dealer_name}</div>
        <div>{r.dealer_address}</div>
        <div>
          {r.state_name} ginseng dealer {r.dealer_license}
          {r.dealer_phone ? ` · ${r.dealer_phone}` : ""}
        </div>
      </div>
      <div className="rl">
        <span>Date</span>
        <span>{r.date}</span>
      </div>
      <div className="rl">
        <span>Seller</span>
        <span>{r.digger_name}</span>
      </div>
      {r.digger_id_masked && (
        <div className="rl">
          <span>Photo ID</span>
          <span>{r.digger_id_masked}</span>
        </div>
      )}
      {r.lines.map((l) => (
        <div className="rl" key={l.label}>
          <span>{l.label}</span>
          <span>{l.value}</span>
        </div>
      ))}
      <div className="rl">
        <span>Weight</span>
        <span>{r.weight}</span>
      </div>
      {r.price_per_lb && (
        <div className="rl">
          <span>Price</span>
          <span>{r.price_per_lb}</span>
        </div>
      )}
      <div className="big">
        <span>Paid</span>
        <span className="tt">{r.total}</span>
      </div>
      <div style={{ fontWeight: 700, marginBottom: 2 }}>Your {r.season_label} season</div>
      {r.season_lines.map((l) => (
        <div className="rl" key={l.label}>
          <span>{l.label}</span>
          <span>{l.value}</span>
        </div>
      ))}
      <div className="qr" dangerouslySetInnerHTML={{ __html: r.qr_svg }} />
      <div className="code">{r.verification_code}</div>
      <div className="foot">{r.footer}</div>
    </div>
  );
}

/** Renders the receipt into a print-only root outside the app. */
export function ReceiptPrint({ r }: { r: Receipt }) {
  let root = document.getElementById("print-root");
  if (!root) {
    root = document.createElement("div");
    root.id = "print-root";
    document.body.appendChild(root);
  }
  return createPortal(<ReceiptView r={r} />, root);
}
