import { BookOpenText, Download, Search } from "lucide-react";
import { useState } from "react";
import { Page } from "../components/Page";
import { PurchaseDrawer } from "../components/PurchaseDrawer";
import { Button, Check, Empty, Input, Pill, Seg, Select } from "../components/ui";
import { useApp } from "../context";
import { lb, money, seasonLabel, shortDate, time } from "../format";
import { useCall, useDebounced } from "../hooks";
import { exportFile } from "../platform";
import type { Purchase } from "../types";

export default function Ledger() {
  const { season, nav, tick, bump } = useApp();
  const [q, setQ] = useState("");
  const [cond, setCond] = useState<"all" | "green" | "dry">("all");
  const [voided, setVoided] = useState(false);
  const [yr, setYr] = useState<number | null>(season?.season ?? null);
  const [open, setOpen] = useState<number | null>((nav.params.purchase as number) ?? null);
  const dq = useDebounced(q, 200);
  const filter = { season: yr ?? undefined, search: dq || undefined, condition: cond === "all" ? undefined : cond, include_voided: voided, limit: 1000 };
  const { data, reload } = useCall<{ items: Purchase[]; total: number }>("purchases_list", { filter }, [JSON.stringify(filter), tick]);
  const items = data?.items ?? [];
  const live = items.filter((p) => !p.voided);
  const seasons = season ? [season.season, season.season - 1, season.season - 2, season.season - 3, season.season - 4] : [];

  return (
    <Page
      title="Ledger"
      subtitle={`${data?.total ?? 0} records${yr ? ` · season ${seasonLabel(yr)}` : ""}`}
      actions={
        <Button icon={<Download size={16} />} onClick={() => void exportFile("ledger_csv", { season: yr }, `ledger-${season?.state}-${yr}.csv`)}>
          Export CSV
        </Button>
      }
    >
      <div className="toolbar">
        <div className="search">
          <Search size={16} />
          <Input placeholder="Search record no., seller or county" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search ledger" />
        </div>
        <Seg value={cond} onChange={setCond} options={[{ value: "all", label: "All" }, { value: "green", label: "Green" }, { value: "dry", label: "Dry" }]} />
        <Select style={{ width: 172 }} value={yr ?? ""} onChange={(e) => setYr(e.target.value ? Number(e.target.value) : null)} aria-label="Season">
          {seasons.map((s) => (
            <option key={s} value={s}>
              Season {seasonLabel(s)}
            </option>
          ))}
          <option value="">All seasons</option>
        </Select>
        <Check checked={voided} onChange={setVoided}>
          Show void
        </Check>
        <div className="grow" />
        <span className="small muted">
          {live.length} shown · {lb(live.filter((p) => p.condition === "green").reduce((a, p) => a + p.weight_mg, 0), 2)} green · {lb(live.filter((p) => p.condition === "dry").reduce((a, p) => a + p.weight_mg, 0), 2)} dry · {money(live.reduce((a, p) => a + p.total_cents, 0))}
        </span>
      </div>
      <div className="card">
        {items.length === 0 ? (
          <Empty icon={<BookOpenText size={22} />} title="No records match">
            Purchases recorded at the buying table appear here.
          </Empty>
        ) : (
          <div className="tbl-wrap" style={{ maxHeight: "calc(100vh - 230px)" }}>
            <table className="tbl">
              <thead>
                <tr>
                  <th>Record</th>
                  <th>Date</th>
                  <th>Seller</th>
                  <th>Photo ID</th>
                  <th>County</th>
                  <th>Roots</th>
                  <th className="num">Weight</th>
                  <th className="num">Price / lb</th>
                  <th className="num">Paid</th>
                  <th>Batch</th>
                </tr>
              </thead>
              <tbody>
                {items.map((p) => (
                  <tr key={p.id} className={["clickable", p.voided && "void", open === p.id && "selected"].filter(Boolean).join(" ")} onClick={() => setOpen(p.id)}>
                    <td className="mono">{p.serial}</td>
                    <td className="nowrap">
                      {shortDate(p.purchased_at)} <span className="muted small">{time(p.purchased_at)}</span>
                    </td>
                    <td>
                      {p.digger.first_name} {p.digger.last_name}
                      {p.overrides.length > 0 && (
                        <span style={{ marginLeft: 6 }}>
                          <Pill tone="warn">override</Pill>
                        </span>
                      )}
                    </td>
                    <td className="mono small">{p.digger.id_number ? `••${p.digger.id_number.slice(-4)}` : "—"}</td>
                    <td>
                      {p.harvest_county}
                      {p.harvest_state !== p.dealer_state ? `, ${p.harvest_state}` : ""}
                    </td>
                    <td>{p.voided ? <Pill tone="bad">Void</Pill> : <Pill tone={p.condition === "green" ? "green" : "dry"}>{p.condition === "green" ? "Green" : "Dry"}</Pill>}</td>
                    <td className="num">{lb(p.weight_mg)}</td>
                    <td className="num">{money(p.price_per_lb_cents)}</td>
                    <td className="num">{money(p.total_cents)}</td>
                    <td className="muted">{p.batch_number ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
      {open && (
        <PurchaseDrawer
          id={open}
          onClose={() => setOpen(null)}
          onChanged={() => {
            void reload();
            bump();
          }}
        />
      )}
    </Page>
  );
}
