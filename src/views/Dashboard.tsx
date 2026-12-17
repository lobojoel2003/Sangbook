import { AlertTriangle, ArrowRight, Boxes, CalendarClock, FileText, Leaf, MessageSquare, ShoppingBasket, Sprout, Users } from "lucide-react";
import { LeafArt } from "../components/Logo";
import { Page } from "../components/Page";
import { Banner, Button, Card, Empty, Pill, Spinner, Stat } from "../components/ui";
import { useApp } from "../context";
import { date, lb, money, MONTH_NAMES, shortDate, time } from "../format";
import { useCall } from "../hooks";
import type { Dashboard as Dash, WindowStatus } from "../types";

function greeting(iso: string): string {
  const h = Number(iso.slice(11, 13));
  return h < 12 ? "Good morning" : h < 17 ? "Good afternoon" : "Good evening";
}

function windowText(w: WindowStatus): string {
  if (w.open) return w.closes_on ? `Open until ${shortDate(w.closes_on)}` : "Open";
  return w.opens_on ? `Opens ${shortDate(w.opens_on)}` : "Closed";
}

function niceMax(v: number): number {
  if (v <= 0) return 1;
  const p = Math.pow(10, Math.floor(Math.log10(v)));
  const n = v / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * p;
}

export default function Dashboard() {
  const { navigate, dealer, tick, info } = useApp();
  const { data, error } = useCall<Dash>("dashboard", {}, [tick]);

  if (error) return <Page title="Overview"><Banner tone="bad">{error}</Banner></Page>;
  if (!data) return <Page title="Overview"><Spinner /></Page>;

  const s = data.info;
  const firstName = dealer?.contact_name?.split(" ")[0];
  const weeks = data.weeks;
  const maxLb = niceMax(Math.max(...weeks.map((w) => (w.green_mg + w.dry_mg) / 453_592.37), 0.1));
  const countyMax = Math.max(...data.counties.map((c) => c.green_mg + c.dry_mg), 1);
  const counties = [...data.counties].sort((a, b) => b.green_mg + b.dry_mg - (a.green_mg + a.dry_mg)).slice(0, 7);
  const todayLabel = `${MONTH_NAMES[Number(s.today.slice(5, 7)) - 1]} ${Number(s.today.slice(8, 10))}, ${s.today.slice(0, 4)}`;

  return (
    <Page title="Overview" subtitle={`${s.state_name} · season ${data.season_label} · rules v${s.rules_version}`}>
      <div className="stack loose">
        <div className="hero">
          <div className="welcome">
            <LeafArt className="leaf" />
            <h2>
              {greeting(info.now)}
              {firstName ? `, ${firstName}` : ""}.
            </h2>
            <p>
              {todayLabel}. {s.green.open || s.dry.open ? "The buying season is open." : "The buying season is closed; finish certification and reports."} {data.today.purchases > 0 ? `${data.today.purchases} purchase${data.today.purchases === 1 ? "" : "s"} recorded today for ${money(data.today.paid_cents)}.` : "No purchases yet today."}
            </p>
            <div className="windows">
              {[
                ["Buy green", s.green],
                ["Buy dry", s.dry],
                ["Digging season", s.harvest],
              ].map(([t, w]) => (
                <div className="w" key={t as string}>
                  <div className="t">{t as string}</div>
                  <div className="s">
                    <i className={`dot ${(w as WindowStatus).open ? "on" : "off"}`} />
                    {(w as WindowStatus).open ? "Open" : "Closed"}
                  </div>
                  <div className="d">{windowText(w as WindowStatus)}</div>
                </div>
              ))}
            </div>
            <div className="row">
              <Button variant="primary" size="lg" icon={<ShoppingBasket size={18} />} onClick={() => navigate("buy")}>
                Open the buying table
              </Button>
              <Button variant="ghost" icon={<Boxes size={17} />} onClick={() => navigate("batches")}>
                Certification
              </Button>
            </div>
          </div>
          <Card title="Coming up" icon={<CalendarClock size={17} className="muted" />}>
            <div className="deadlines">
              {s.deadlines.length === 0 && <p className="muted">No dated deadlines in the {s.state_name} rules.</p>}
              {s.deadlines.slice(0, 4).map((d) => (
                <div className="deadline" key={d.label}>
                  <div className="cal" aria-hidden="true">
                    <div className="m">{MONTH_NAMES[Number(d.date.slice(5, 7)) - 1].slice(0, 3)}</div>
                    <div className="d">{Number(d.date.slice(8, 10))}</div>
                  </div>
                  <div className="grow">
                    <div style={{ fontWeight: 600 }}>{d.label}</div>
                    <div className="small muted">{date(d.date)}</div>
                  </div>
                  <Pill tone={d.days <= 14 ? "bad" : d.days <= 45 ? "warn" : "outline"}>{d.days === 0 ? "Today" : `${d.days} days`}</Pill>
                </div>
              ))}
            </div>
          </Card>
        </div>

        <div className="grid4">
          <Stat k="Paid this season" icon={<FileText size={14} />} v={money(data.season.paid_cents)} s={`${data.season.purchases} purchases · ${data.season.voided} void`} />
          <Stat k="Green bought" icon={<Sprout size={14} />} v={lb(data.season.green_mg, 2)} s={`${lb(data.unbatched_green_mg, 2)} not yet batched`} />
          <Stat k="Dry bought" icon={<Leaf size={14} />} v={lb(data.season.dry_mg, 2)} s={`${lb(data.unbatched_dry_mg, 2)} not yet batched`} />
          <Stat k="Diggers" icon={<Users size={14} />} v={data.season.diggers} s={`${data.counties.length} counties of harvest`} />
        </div>

        {(data.unbatched > 0 || data.outbox_pending > 0 || (data.serials_left != null && data.serials_left <= 10) || s.verification === "draft") && (
          <div className="stack tight">
            {data.serials_left != null && data.serials_left <= 10 && (
              <Banner tone={data.serials_left === 0 ? "bad" : "warn"} title={`${data.serials_left} state form number${data.serials_left === 1 ? "" : "s"} left`}>
                Request the next block of serial-numbered forms and add it in Settings → Forms.
              </Banner>
            )}
            {data.unbatched > 0 && (
              <div className="banner info">
                <Boxes size={17} />
                <div className="grow">
                  <strong>{data.unbatched} purchases are not in a certification batch.</strong> Roots must be certified before they leave {s.state_name}.
                </div>
                <Button size="sm" onClick={() => navigate("batches")}>
                  Batch them <ArrowRight size={14} />
                </Button>
              </div>
            )}
            {data.outbox_pending > 0 && (
              <div className="banner warn">
                <MessageSquare size={17} />
                <div className="grow">{data.outbox_pending === 1 ? "1 texted receipt is" : `${data.outbox_pending} texted receipts are`} waiting to send.</div>
                <Button size="sm" onClick={() => navigate("settings", { tab: "receipts" })}>
                  Outbox
                </Button>
              </div>
            )}
            {s.verification === "draft" && (
              <div className="banner warn">
                <AlertTriangle size={17} />
                <div className="grow">
                  The {s.state_name} rules (v{s.rules_version}) are a draft compiled from public sources. Confirm dates with {s.agency.program ?? s.agency.name}; a coordinator can publish a verified file.
                </div>
                <Button size="sm" onClick={() => navigate("settings", { tab: "rules" })}>
                  View rules
                </Button>
              </div>
            )}
          </div>
        )}

        <div className="grid2" style={{ gridTemplateColumns: "1.5fr 1fr" }}>
          <Card
            title="Weight bought by week"
            actions={
              <div className="legend" aria-label="Legend">
                <span>
                  <i style={{ background: "var(--green-root)" }} />
                  Green
                </span>
                <span>
                  <i style={{ background: "var(--dry-root)" }} />
                  Dry
                </span>
              </div>
            }
          >
            {weeks.length === 0 ? (
              <Empty icon={<Sprout size={22} />} title="No purchases yet this season" />
            ) : (
              <>
                <div className="chart-plot">
                  <div className="chart-grid" aria-hidden="true">
                    {[1, 0.5, 0].map((f) => (
                      <div key={f}>
                        <span>{(maxLb * f).toLocaleString("en-US", { maximumFractionDigits: 1 })} lb</span>
                      </div>
                    ))}
                  </div>
                  <div className="bars" role="img" aria-label="Weekly green and dry weight bought this season">
                    {weeks.map((w) => {
                      const g = w.green_mg / 453_592.37;
                      const d = w.dry_mg / 453_592.37;
                      return (
                        <div className="b" key={w.week} data-tip={`Week ${w.week.slice(6)}\nGreen ${g.toFixed(2)} lb\nDry ${d.toFixed(2)} lb`}>
                          {g > 0 && <span className={`g ${d === 0 ? "top" : ""}`} style={{ height: `${(g / maxLb) * 100}%` }} />}
                          {d > 0 && <span className="y top" style={{ height: `${(d / maxLb) * 100}%` }} />}
                        </div>
                      );
                    })}
                  </div>
                </div>
                <div className="bar-axis">
                  <span>{weeks[0]?.week.replace("-W", " · week ")}</span>
                  <span>{weeks[weeks.length - 1]?.week.replace("-W", " · week ")}</span>
                </div>
              </>
            )}
          </Card>
          <Card title="Counties of harvest" actions={<Button size="sm" variant="ghost" onClick={() => navigate("reports")}>Report <ArrowRight size={14} /></Button>}>
            {counties.length === 0 ? (
              <p className="muted">Nothing bought yet.</p>
            ) : (
              <div>
                {counties.map((c) => {
                  const total = c.green_mg + c.dry_mg;
                  return (
                    <div className="county-bar" key={c.county + c.harvest_state} title={`${c.county}: green ${lb(c.green_mg, 2)}, dry ${lb(c.dry_mg, 2)}, ${c.purchases} purchases`}>
                      <span style={{ fontWeight: 560 }}>{c.county}</span>
                      <div className="track">
                        {c.green_mg > 0 && <span className={`g ${c.dry_mg === 0 ? "end" : ""}`} style={{ width: `${(c.green_mg / countyMax) * 100}%` }} />}
                        {c.dry_mg > 0 && <span className="y end" style={{ width: `${(c.dry_mg / countyMax) * 100}%` }} />}
                      </div>
                      <span className="right small ink2">{lb(total, 1)}</span>
                    </div>
                  );
                })}
              </div>
            )}
          </Card>
        </div>

        <Card title="Latest purchases" actions={<Button size="sm" variant="ghost" onClick={() => navigate("ledger")}>Full ledger <ArrowRight size={14} /></Button>} pad={false}>
          {data.recent.length === 0 ? (
            <Empty icon={<ShoppingBasket size={22} />} title="No purchases yet" action={<Button variant="primary" onClick={() => navigate("buy")}>Record the first purchase</Button>}>
              Purchases you record at the buying table appear here.
            </Empty>
          ) : (
            <div className="tbl-wrap">
              <table className="tbl">
                <thead>
                  <tr>
                    <th>Record</th>
                    <th>When</th>
                    <th>Digger</th>
                    <th>County</th>
                    <th>Roots</th>
                    <th className="num">Weight</th>
                    <th className="num">Paid</th>
                    <th>Batch</th>
                  </tr>
                </thead>
                <tbody>
                  {data.recent.map((p) => (
                    <tr key={p.id} className="clickable" onClick={() => navigate("ledger", { purchase: p.id })}>
                      <td className="mono">{p.serial}</td>
                      <td className="nowrap">
                        {shortDate(p.purchased_at)} <span className="muted">{time(p.purchased_at)}</span>
                      </td>
                      <td>{p.digger.first_name} {p.digger.last_name}</td>
                      <td>{p.harvest_county}</td>
                      <td>
                        <Pill tone={p.condition === "green" ? "green" : "dry"}>{p.condition === "green" ? "Green" : "Dry"}</Pill>
                      </td>
                      <td className="num">{lb(p.weight_mg)}</td>
                      <td className="num">{money(p.total_cents)}</td>
                      <td className="muted">{p.batch_number ?? "—"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      </div>
    </Page>
  );
}
