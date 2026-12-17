import { Download, ExternalLink, FileText } from "lucide-react";
import { useState } from "react";
import { Page } from "../components/Page";
import { Banner, Button, Card, Select, Stat } from "../components/ui";
import { useApp } from "../context";
import { date, daysUntil, lb, money, MONTH_NAMES, seasonLabel } from "../format";
import { useCall } from "../hooks";
import { exportFile } from "../platform";
import type { AnnualReport } from "../types";

export default function Reports() {
  const { season, tick } = useApp();
  const [yr, setYr] = useState(season?.season ?? 0);
  const { data: r } = useCall<AnnualReport>("report_annual", { season: yr }, [yr, tick]);
  if (!season || !r) return <Page title="Reports">{null}</Page>;
  const due = r.due ? daysUntil(r.due, season.today) : null;
  return (
    <Page
      title="Reports"
      subtitle={`${r.report_name} · ${r.state_name} · ${date(r.from)} – ${date(r.to)}`}
      actions={
        <>
          <Select style={{ width: 172 }} value={yr} onChange={(e) => setYr(Number(e.target.value))} aria-label="Season">
            {[0, 1, 2, 3, 4].map((i) => (
              <option key={i} value={season.season - i}>
                Season {seasonLabel(season.season - i)}
              </option>
            ))}
          </Select>
          <Button icon={<Download size={16} />} onClick={() => void exportFile("report_annual_csv", { season: yr }, `annual-report-${r.state}-${yr}.csv`)}>
            CSV
          </Button>
          <Button variant="primary" icon={<FileText size={16} />} onClick={() => void exportFile("report_annual_pdf", { season: yr }, `annual-report-${r.state}-${yr}.pdf`, true)}>
            Annual report PDF
          </Button>
        </>
      }
    >
      <div className="stack loose">
        {r.due && (
          <Banner tone={due != null && due <= 30 && due >= 0 ? "warn" : "info"} title={`${r.report_name} due ${date(r.due)}${due != null && due >= 0 ? ` (${due} days)` : ""}`}>
            Totals below come straight from the ledger; void records are excluded. {season.portal && (
              <a href={season.portal.url} target="_blank" rel="noreferrer">
                {season.portal.name} <ExternalLink size={12} />
              </a>
            )}
          </Banner>
        )}
        <div className="grid4">
          <Stat k="Purchases" v={r.totals.purchases} s={`${r.totals.diggers} diggers · ${r.totals.voided} void`} />
          <Stat k="Green bought" v={lb(r.totals.green_mg, 2)} />
          <Stat k="Dry bought" v={lb(r.totals.dry_mg, 2)} />
          <Stat k="Paid to diggers" v={money(r.totals.paid_cents)} />
        </div>
        <div className="grid2" style={{ gridTemplateColumns: "1.4fr 1fr" }}>
          <Card title="By county of harvest" pad={false}>
            <table className="tbl">
              <thead>
                <tr>
                  <th>County</th>
                  <th>State</th>
                  <th className="num">Purchases</th>
                  <th className="num">Diggers</th>
                  <th className="num">Green</th>
                  <th className="num">Dry</th>
                  <th className="num">Paid</th>
                </tr>
              </thead>
              <tbody>
                {r.counties.map((c) => (
                  <tr key={c.harvest_state + c.county}>
                    <td>{c.county}</td>
                    <td>{c.harvest_state}</td>
                    <td className="num">{c.purchases}</td>
                    <td className="num">{c.diggers}</td>
                    <td className="num">{lb(c.green_mg)}</td>
                    <td className="num">{lb(c.dry_mg)}</td>
                    <td className="num">{money(c.paid_cents)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <td>Total</td>
                  <td />
                  <td className="num">{r.totals.purchases}</td>
                  <td className="num">{r.totals.diggers}</td>
                  <td className="num">{lb(r.totals.green_mg)}</td>
                  <td className="num">{lb(r.totals.dry_mg)}</td>
                  <td className="num">{money(r.totals.paid_cents)}</td>
                </tr>
              </tfoot>
            </table>
          </Card>
          <div className="stack">
            <Card title="By month" pad={false}>
              <table className="tbl">
                <thead>
                  <tr>
                    <th>Month</th>
                    <th className="num">Purchases</th>
                    <th className="num">Green</th>
                    <th className="num">Dry</th>
                  </tr>
                </thead>
                <tbody>
                  {r.months.map((m) => (
                    <tr key={m.month}>
                      <td>
                        {MONTH_NAMES[Number(m.month.slice(5, 7)) - 1]} {m.month.slice(0, 4)}
                      </td>
                      <td className="num">{m.purchases}</td>
                      <td className="num">{lb(m.green_mg, 2)}</td>
                      <td className="num">{lb(m.dry_mg, 2)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
            <Card title="Inventory">
              <dl className="kv">
                <dt>Certified</dt>
                <dd>{lb(r.inventory.certified_mg, 2)}</dd>
                <dt>Sold</dt>
                <dd>{lb(r.inventory.sold_mg, 2)} ({lb(r.inventory.exported_mg, 2)} exported)</dd>
                <dt>Uncertified green</dt>
                <dd>{lb(r.inventory.uncertified_green_mg, 2)}</dd>
                <dt>Uncertified dry</dt>
                <dd>{lb(r.inventory.uncertified_dry_mg, 2)}</dd>
                <dt>Out-of-state roots</dt>
                <dd>{lb(r.totals.out_of_state_mg, 2)}</dd>
              </dl>
            </Card>
          </div>
        </div>
        <Card title="Certificates" pad={false}>
          <table className="tbl">
            <thead>
              <tr>
                <th>Batch</th>
                <th>Status</th>
                <th>Certificate / receipt</th>
                <th>Date</th>
                <th className="num">Green in</th>
                <th className="num">Dry in</th>
                <th className="num">Certified</th>
              </tr>
            </thead>
            <tbody>
              {r.batches.map((b) => (
                <tr key={b.id}>
                  <td>{b.number}</td>
                  <td>{b.status.replace("_", " ")}</td>
                  <td className="mono small">{b.certificate_no ?? b.weight_receipt_no ?? "—"}</td>
                  <td>{date(b.certified_on ?? b.weight_receipt_on)}</td>
                  <td className="num">{lb(b.stats.green_mg)}</td>
                  <td className="num">{lb(b.stats.dry_mg)}</td>
                  <td className="num">{b.certified_weight_mg ? lb(b.certified_weight_mg) : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      </div>
    </Page>
  );
}
