import { Download, ExternalLink, FileText, KeyRound, RefreshCw, RotateCcw, Send, ShieldCheck, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "../api";
import { Page } from "../components/Page";
import { Banner, Button, Card, Check, Field, Input, Pill, Seg, Select, Tabs, Textarea, useToast } from "../components/ui";
import { useApp } from "../context";
import { date, dateTime, parseMoney } from "../format";
import { useCall, useInterval } from "../hooks";
import { exportFile, pickFile } from "../platform";
import type { AuditEntry, DealerProfile, OutboxItem, PortInfo, Preferences, RulesSummary, ScaleConfig, ScaleStatus, SerialBook } from "../types";

type Tab = "dealer" | "scale" | "forms" | "receipts" | "rules" | "security" | "audit" | "about";

export default function Settings() {
  const { nav } = useApp();
  const [tab, setTab] = useState<Tab>((nav.params.tab as Tab) ?? "dealer");
  return (
    <Page title="Settings" subtitle="Your license, hardware, forms and the protection of your records">
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          { value: "dealer", label: "Dealer" },
          { value: "scale", label: "Scale" },
          { value: "forms", label: "Forms" },
          { value: "receipts", label: "Receipts & texting" },
          { value: "rules", label: "State rules" },
          { value: "security", label: "Security & backup" },
          { value: "audit", label: "Audit log" },
          { value: "about", label: "About" },
        ]}
      />
      {tab === "dealer" && <DealerTab />}
      {tab === "scale" && <ScaleTab />}
      {tab === "forms" && <FormsTab />}
      {tab === "receipts" && <ReceiptsTab />}
      {tab === "rules" && <RulesTab />}
      {tab === "security" && <SecurityTab />}
      {tab === "audit" && <AuditTab />}
      {tab === "about" && <AboutTab />}
    </Page>
  );
}

function DealerTab() {
  const { dealer, prefs, refresh } = useApp();
  const toast = useToast();
  const [d, setD] = useState<DealerProfile | null>(dealer);
  const [p, setP] = useState<Preferences | null>(prefs);
  const [prices, setPrices] = useState({ green: prefs?.default_green_price_cents != null ? (prefs.default_green_price_cents / 100).toFixed(2) : "", dry: prefs?.default_dry_price_cents != null ? (prefs.default_dry_price_cents / 100).toFixed(2) : "" });
  const [error, setError] = useState<string | null>(null);
  if (!d || !p) return null;
  const set = <K extends keyof DealerProfile>(k: K, v: DealerProfile[K]) => setD({ ...d, [k]: v });
  async function save() {
    setError(null);
    try {
      await call("dealer_update", { dealer: d });
      await call("preferences_update", { preferences: { ...p, default_green_price_cents: parseMoney(prices.green), default_dry_price_cents: parseMoney(prices.dry) } });
      await refresh();
      toast("Settings saved");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <Card title="Dealer license">
        <div className="grid2">
          <Field label="Business name" className="span2">
            <Input value={d.business_name} onChange={(e) => set("business_name", e.target.value)} />
          </Field>
          <Field label="License number">
            <Input className="mono" value={d.license_no} onChange={(e) => set("license_no", e.target.value)} />
          </Field>
          <Field label="License expires">
            <Input type="date" value={d.license_expires ?? ""} onChange={(e) => set("license_expires", e.target.value || null)} />
          </Field>
          <Field label="Contact name">
            <Input value={d.contact_name} onChange={(e) => set("contact_name", e.target.value)} />
          </Field>
          <Field label="Phone">
            <Input value={d.phone ?? ""} onChange={(e) => set("phone", e.target.value || null)} />
          </Field>
          <Field label="Street or PO box" className="span2">
            <Input value={d.street} onChange={(e) => set("street", e.target.value)} />
          </Field>
          <Field label="City">
            <Input value={d.city} onChange={(e) => set("city", e.target.value)} />
          </Field>
          <div className="grid2">
            <Field label="State">
              <Input value={d.state} maxLength={2} onChange={(e) => set("state", e.target.value.toUpperCase())} />
            </Field>
            <Field label="ZIP">
              <Input value={d.zip} onChange={(e) => set("zip", e.target.value)} />
            </Field>
          </div>
          <Field label="Email" className="span2">
            <Input value={d.email ?? ""} onChange={(e) => set("email", e.target.value || null)} />
          </Field>
        </div>
      </Card>
      <div className="stack">
        <Card title="Buying defaults">
          <div className="grid2">
            <Field label="Default green price / lb">
              <Input inputMode="decimal" value={prices.green} onChange={(e) => setPrices({ ...prices, green: e.target.value })} placeholder="$" />
            </Field>
            <Field label="Default dry price / lb">
              <Input inputMode="decimal" value={prices.dry} onChange={(e) => setPrices({ ...prices, dry: e.target.value })} placeholder="$" />
            </Field>
            <Field label="Show weights in">
              <Select value={p.display_unit} onChange={(e) => setP({ ...p, display_unit: e.target.value as Preferences["display_unit"] })}>
                <option value="lb">Pounds</option>
                <option value="oz">Ounces</option>
                <option value="g">Grams</option>
              </Select>
            </Field>
            <Field label="Lock after (minutes idle)" hint="0 turns auto-lock off">
              <Input type="number" min={0} value={p.auto_lock_minutes} onChange={(e) => setP({ ...p, auto_lock_minutes: Number(e.target.value) })} />
            </Field>
          </div>
        </Card>
        <Banner tone="info">Your licensed state is {d.license_state}. Moving to another state means a new ledger, because each state's records and serial numbers are kept separately.</Banner>
        {error && <Banner tone="bad">{error}</Banner>}
        <Button variant="primary" onClick={save} style={{ alignSelf: "flex-start" }}>
          Save changes
        </Button>
      </div>
    </div>
  );
}

const POLL_PRESETS: [string, string][] = [
  ["", "Scale streams readings"],
  ["P", "Ohaus (P)"],
  ["Q", "A&D (Q)"],
  ["SI", "Mettler Toledo SICS (SI)"],
  ["W", "CAS / Adam (W)"],
];

function ScaleTab() {
  const toast = useToast();
  const { data: cfg } = useCall<ScaleConfig>("scale_config_get");
  const [c, setC] = useState<ScaleConfig | null>(null);
  const [ports, setPorts] = useState<PortInfo[]>([]);
  const [status, setStatus] = useState<ScaleStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => setC(cfg), [cfg]);
  useEffect(() => void call<PortInfo[]>("scale_ports").then(setPorts), []);
  useInterval(() => void call<ScaleStatus>("scale_status").then(setStatus), 400);
  if (!c) return null;
  const set = <K extends keyof ScaleConfig>(k: K, v: ScaleConfig[K]) => setC({ ...c, [k]: v });
  async function save() {
    setError(null);
    try {
      setStatus(await call<ScaleStatus>("scale_config_set", { config: c }));
      toast("Scale settings saved");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <Card title="Connection">
        <div className="stack">
          <Seg
            value={c.mode}
            onChange={(v) => set("mode", v)}
            options={[
              { value: "serial", label: "Serial / USB scale" },
              { value: "manual", label: "Type weights" },
              { value: "simulated", label: "Training scale" },
            ]}
          />
          {c.mode === "serial" && (
            <div className="grid2">
              <Field label="Port">
                <div className="row">
                  <Select className="grow" value={c.port ?? ""} onChange={(e) => set("port", e.target.value || null)}>
                    <option value="">Choose…</option>
                    {ports.map((p) => (
                      <option key={p.name} value={p.name}>
                        {p.name} {p.description ? `— ${p.description}` : ""}
                      </option>
                    ))}
                  </Select>
                  <button className="icon-btn" aria-label="Refresh ports" onClick={() => void call<PortInfo[]>("scale_ports").then(setPorts)}>
                    <RefreshCw size={15} />
                  </button>
                </div>
              </Field>
              <Field label="Baud rate">
                <Select value={c.baud} onChange={(e) => set("baud", Number(e.target.value))}>
                  {[1200, 2400, 4800, 9600, 19200, 38400].map((b) => (
                    <option key={b}>{b}</option>
                  ))}
                </Select>
              </Field>
              <Field label="Reading mode" className="span2" hint="Most scales can stream continuously; others answer a print command.">
                <Select value={c.poll_command ?? ""} onChange={(e) => set("poll_command", e.target.value || null)}>
                  {POLL_PRESETS.map(([v, l]) => (
                    <option key={v} value={v}>
                      {l}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
          )}
          {c.mode === "simulated" && <Banner tone="info">The training scale lets new staff practise at the buying table. Use “Place roots” on the buying table to put a weight on it.</Banner>}
          <div className="card pad" style={{ background: "var(--forest-950)", color: "#fff", border: "none" }}>
            <div className="small" style={{ color: "var(--forest-300)" }}>
              LIVE READING
            </div>
            <div className="display" style={{ fontSize: 36 }}>
              {status?.reading ? `${(status.reading.weight_mg / 453_592.37).toFixed(3)} lb` : "—"}
            </div>
            <div className="small mono" style={{ color: "#b7cdc1" }}>
              {status?.error ?? status?.reading?.raw ?? (status?.connected ? "Waiting for data…" : "Not connected")}
            </div>
          </div>
        </div>
      </Card>
      <div className="stack">
        <Card title="Legal-for-trade paperwork">
          <div className="grid2">
            <div className="span2">
              <Check checked={c.legal_for_trade} onChange={(v) => set("legal_for_trade", v)}>
                This scale is legal for trade (NTEP-approved, Class III or better) and sealed by weights & measures.
              </Check>
            </div>
            <Field label="Make and model">
              <Input value={c.make_model ?? ""} onChange={(e) => set("make_model", e.target.value || null)} />
            </Field>
            <Field label="Serial number">
              <Input value={c.serial_number ?? ""} onChange={(e) => set("serial_number", e.target.value || null)} />
            </Field>
            <Field label="NTEP certificate (CC) no.">
              <Input className="mono" value={c.ntep_cc ?? ""} onChange={(e) => set("ntep_cc", e.target.value || null)} />
            </Field>
            <Field label="Inspection expires">
              <Input type="date" value={c.inspection_expires ?? ""} onChange={(e) => set("inspection_expires", e.target.value || null)} />
            </Field>
          </div>
        </Card>
        {error && <Banner tone="bad">{error}</Banner>}
        <Button variant="primary" onClick={save} style={{ alignSelf: "flex-start" }}>
          Save and connect
        </Button>
      </div>
    </div>
  );
}

function FormsTab() {
  const { season } = useApp();
  const toast = useToast();
  const { data, reload } = useCall<{ source: string; format: string; books: SerialBook[]; left: number | null }>("serial_books");
  const [first, setFirst] = useState("");
  const [last, setLast] = useState("");
  const [error, setError] = useState<string | null>(null);
  if (!data || !season) return null;
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <Card title="Purchase form numbers">
        {data.source === "state_issued" ? (
          <div className="stack">
            <p className="ink2">{season.state_name} issues serial-numbered purchase forms. Enter each block you receive; Sangbook uses the numbers in order and warns you before they run out.</p>
            <table className="tbl">
              <thead>
                <tr>
                  <th>Block</th>
                  <th>Next</th>
                  <th className="num">Left</th>
                  <th>Added</th>
                </tr>
              </thead>
              <tbody>
                {data.books.map((b) => (
                  <tr key={b.id}>
                    <td className="mono">
                      {b.first}–{b.last}
                    </td>
                    <td className="mono">{b.remaining > 0 ? b.next : "used up"}</td>
                    <td className="num">{b.remaining}</td>
                    <td className="small muted">{date(b.added_at)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="row top">
              <Field label="First number">
                <Input className="mono" value={first} onChange={(e) => setFirst(e.target.value)} />
              </Field>
              <Field label="Last number">
                <Input className="mono" value={last} onChange={(e) => setLast(e.target.value)} />
              </Field>
              <Button
                variant="primary"
                style={{ marginTop: 22 }}
                onClick={async () => {
                  setError(null);
                  try {
                    await call("serial_book_add", { first: Number(first), last: Number(last) });
                    setFirst("");
                    setLast("");
                    toast("Form numbers added");
                    void reload();
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  }
                }}
              >
                Add block
              </Button>
            </div>
            {error && <Banner tone="bad">{error}</Banner>}
            <Pill tone={data.left === 0 ? "bad" : (data.left ?? 0) <= 10 ? "warn" : "ok"}>{data.left} numbers left</Pill>
          </div>
        ) : (
          <p className="ink2">
            Sangbook numbers your {season.state_name} purchase records itself, per season, as <span className="mono">{data.format}</span>.
          </p>
        )}
      </Card>
      <Card title="Printable forms">
        <div className="stack">
          <p className="ink2">Forms are drawn from versioned layouts in the rules data, so a state coordinator can line them up with official stock.</p>
          <Button icon={<FileText size={16} />} onClick={() => void exportFile("permission_form_pdf", {}, "landowner-permission.pdf", true)}>
            Blank landowner permission form
          </Button>
        </div>
      </Card>
    </div>
  );
}

function ReceiptsTab() {
  const toast = useToast();
  const { prefs, refresh } = useApp();
  const { data } = useCall<{ config: { enabled: boolean; account_sid: string | null; from_number: string | null }; has_token: boolean; can_send: boolean }>("sms_config_get");
  const { data: outbox, reload } = useCall<OutboxItem[]>("outbox_list", { pending: false });
  const [cfg, setCfg] = useState({ enabled: false, account_sid: "", auth_token: "", from_number: "" });
  const [footer, setFooter] = useState(prefs?.receipt_footer ?? "");
  useEffect(() => {
    if (data) setCfg({ enabled: data.config.enabled, account_sid: data.config.account_sid ?? "", auth_token: "", from_number: data.config.from_number ?? "" });
  }, [data]);
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <div className="stack">
        <Card title="Texted receipts">
          <div className="stack">
            <p className="ink2">Receipts are queued in the encrypted ledger first, so nothing is lost without signal. They send through your Twilio account when you are online.</p>
            <Check checked={cfg.enabled} onChange={(v) => setCfg({ ...cfg, enabled: v })}>
              Send texted receipts
            </Check>
            <div className="grid2">
              <Field label="Twilio account SID">
                <Input className="mono" value={cfg.account_sid} onChange={(e) => setCfg({ ...cfg, account_sid: e.target.value })} />
              </Field>
              <Field label="Auth token" hint={data?.has_token ? "Saved. Leave blank to keep it." : "Stored only in the encrypted ledger."}>
                <Input type="password" value={cfg.auth_token} onChange={(e) => setCfg({ ...cfg, auth_token: e.target.value })} />
              </Field>
              <Field label="Send from number">
                <Input value={cfg.from_number} onChange={(e) => setCfg({ ...cfg, from_number: e.target.value })} placeholder="+1…" />
              </Field>
            </div>
            <Button
              variant="primary"
              style={{ alignSelf: "flex-start" }}
              onClick={async () => {
                await call("sms_config_set", { config: { ...cfg, auth_token: cfg.auth_token || null } });
                toast("Texting settings saved");
              }}
            >
              Save
            </Button>
          </div>
        </Card>
        <Card title="Receipt footer">
          <div className="stack">
            <Textarea value={footer} onChange={(e) => setFooter(e.target.value)} placeholder="e.g. Thank you! Buying Tue–Sat, 8–5." />
            <Button
              style={{ alignSelf: "flex-start" }}
              onClick={async () => {
                if (!prefs) return;
                await call("preferences_update", { preferences: { ...prefs, receipt_footer: footer || null } });
                await refresh();
                toast("Footer saved");
              }}
            >
              Save footer
            </Button>
          </div>
        </Card>
      </div>
      <Card
        title="Outbox"
        actions={
          <Button
            size="sm"
            icon={<Send size={14} />}
            onClick={async () => {
              try {
                const r = await call<{ sent: number; failed: number; offline: boolean }>("outbox_send");
                toast(r.offline ? "Still offline" : `${r.sent} sent, ${r.failed} failed`);
              } catch (e) {
                toast("Could not send", e instanceof Error ? e.message : String(e), "bad");
              }
              void reload();
            }}
          >
            Send now
          </Button>
        }
        pad={false}
      >
        <table className="tbl">
          <thead>
            <tr>
              <th>Queued</th>
              <th>To</th>
              <th>Status</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {(outbox ?? []).map((m) => (
              <tr key={m.id} title={m.body}>
                <td className="small">{dateTime(m.created_at)}</td>
                <td className="mono small">{m.recipient}</td>
                <td>
                  <Pill tone={m.status === "sent" ? "ok" : m.status === "failed" ? "bad" : m.status === "queued" ? "warn" : "outline"}>{m.status}</Pill>
                  {m.last_error && <div className="tiny muted">{m.last_error}</div>}
                </td>
                <td className="right">
                  {(m.status === "queued" || m.status === "failed") && (
                    <Button size="sm" variant="ghost" onClick={async () => { await call("outbox_cancel", { id: m.id }); void reload(); }}>
                      Cancel
                    </Button>
                  )}
                </td>
              </tr>
            ))}
            {(outbox ?? []).length === 0 && (
              <tr>
                <td colSpan={4} className="muted">
                  No texts yet.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </Card>
    </div>
  );
}

function RulesTab() {
  const { season, refresh } = useApp();
  const toast = useToast();
  const { data, reload } = useCall<RulesSummary[]>("rules_list");
  const { data: mine } = useCall<{ rules: { sources: { title: string; url: string }[]; notes: string[]; verification: { notes: string | null } } }>("rules_get", { state: season?.state });
  const [error, setError] = useState<string | null>(null);
  if (!data || !season) return null;
  const own = data.find((d) => d.state === season.state);
  return (
    <div className="stack loose">
      <div className="grid2" style={{ alignItems: "start" }}>
        <Card title={`${season.state_name} rules in use`} actions={own && <Pill tone={own.verification === "verified" ? "ok" : "warn"}>{own.verification}</Pill>}>
          <div className="stack">
            <dl className="kv">
              <dt>Version</dt>
              <dd className="mono">
                {own?.version} {own?.origin === "installed" && <Pill tone="info">installed update</Pill>}
              </dd>
              <dt>Agency</dt>
              <dd>
                {season.agency.url ? (
                  <a href={season.agency.url} target="_blank" rel="noreferrer">
                    {season.agency.name} <ExternalLink size={12} />
                  </a>
                ) : (
                  season.agency.name
                )}
              </dd>
              <dt>Digging season</dt>
              <dd>{season.harvest.label}</dd>
              <dt>Buy green</dt>
              <dd>{season.green.label}</dd>
              <dt>Buy dry</dt>
              <dd>{season.dry.label}</dd>
              <dt>Keep records</dt>
              <dd>{own?.retention_years} years</dd>
              <dt>Last reviewed</dt>
              <dd>{date(own?.last_reviewed)}</dd>
            </dl>
            {mine?.rules.verification.notes && <p className="small muted">{mine.rules.verification.notes}</p>}
            <div className="section-title">Sources</div>
            <ul style={{ margin: 0, paddingLeft: 18 }} className="small">
              {mine?.rules.sources.map((s) => (
                <li key={s.url}>
                  <a href={s.url} target="_blank" rel="noreferrer">
                    {s.title}
                  </a>
                </li>
              ))}
            </ul>
          </div>
        </Card>
        <Card title="Install a correction">
          <div className="stack">
            <p className="ink2">State ginseng coordinators can publish a corrected rules file. Sangbook validates it and uses it only if its version is newer than the one in use.</p>
            {error && <Banner tone="bad">{error}</Banner>}
            <div className="row">
              <Button
                variant="primary"
                icon={<Upload size={16} />}
                onClick={async () => {
                  const f = await pickFile("application/json,.json");
                  if (!f) return;
                  setError(null);
                  try {
                    const s = await call<RulesSummary>("rules_import", { json: f.text });
                    toast(`${s.name} rules v${s.version} installed`);
                    await refresh();
                    void reload();
                  } catch (e) {
                    setError(e instanceof Error ? e.message : String(e));
                  }
                }}
              >
                Install rules file…
              </Button>
              {own?.origin === "installed" && (
                <Button
                  icon={<RotateCcw size={16} />}
                  onClick={async () => {
                    await call("rules_reset", { state: season.state });
                    await refresh();
                    void reload();
                    toast("Back to the built-in rules");
                  }}
                >
                  Use built-in rules
                </Button>
              )}
            </div>
          </div>
        </Card>
      </div>
      <Card title="All export states" pad={false}>
        <table className="tbl">
          <thead>
            <tr>
              <th>State</th>
              <th>Agency</th>
              <th>Digging season</th>
              <th>Buy green</th>
              <th>Buy dry</th>
              <th className="num">Records kept</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {data.map((r) => (
              <tr key={r.state}>
                <td>
                  <strong>{r.state}</strong> <span className="muted">{r.name}</span>
                </td>
                <td className="small">{r.agency}</td>
                <td className="small">{r.harvest}</td>
                <td className="small">{r.green_purchase.join("; ")}</td>
                <td className="small">{r.dry_purchase.join("; ")}</td>
                <td className="num">{r.retention_years} yr</td>
                <td>
                  <Pill tone={r.verification === "verified" ? "ok" : "warn"}>{r.verification}</Pill>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>
    </div>
  );
}

function SecurityTab() {
  const toast = useToast();
  const [cur, setCur] = useState("");
  const [next, setNext] = useState("");
  const [rec, setRec] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <Card title="Passphrase and recovery key" icon={<KeyRound size={17} className="muted" />}>
        <div className="stack">
          <Field label="Current passphrase">
            <Input type="password" value={cur} onChange={(e) => setCur(e.target.value)} />
          </Field>
          <Field label="New passphrase" hint="At least 8 characters.">
            <Input type="password" value={next} onChange={(e) => setNext(e.target.value)} />
          </Field>
          {error && <Banner tone="bad">{error}</Banner>}
          <div className="row">
            <Button
              variant="primary"
              disabled={!cur || next.length < 8}
              onClick={async () => {
                setError(null);
                try {
                  await call("change_passphrase", { current: cur, new: next });
                  setNext("");
                  toast("Passphrase changed");
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                }
              }}
            >
              Change passphrase
            </Button>
            <Button
              disabled={!cur}
              onClick={async () => {
                setError(null);
                try {
                  const r = await call<{ recovery_key: string }>("rotate_recovery_key", { current: cur });
                  setRec(r.recovery_key);
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                }
              }}
            >
              New recovery key
            </Button>
          </div>
          {rec && (
            <>
              <Banner tone="warn">Write this new recovery key down now. The old one no longer works.</Banner>
              <div className="recovery">{rec}</div>
            </>
          )}
        </div>
      </Card>
      <Card title="Backups" icon={<ShieldCheck size={17} className="muted" />}>
        <div className="stack">
          <p className="ink2">A backup is a single encrypted file holding the ledger and its keyring. It opens only with your passphrase or recovery key, so it is safe to keep on a USB stick or in cloud storage.</p>
          <Button
            variant="primary"
            icon={<Download size={16} />}
            style={{ alignSelf: "flex-start" }}
            onClick={async () => {
              const name = await exportFile("backup_create", {}, `sangbook-${new Date().toISOString().slice(0, 10)}.sangbook-backup`);
              if (name) toast("Backup saved", name);
            }}
          >
            Back up now
          </Button>
          <p className="small muted">To restore on another computer, choose “Restore an existing ledger from a backup” on Sangbook's welcome screen.</p>
        </div>
      </Card>
    </div>
  );
}

function AuditTab() {
  const { data: chain, reload } = useCall<{ entries: number; intact: boolean; first_broken_id: number | null; head: string }>("audit_verify");
  const { data: rows } = useCall<AuditEntry[]>("audit_recent", { limit: 200 });
  return (
    <div className="stack loose">
      {chain && (
        <Banner tone={chain.intact ? "ok" : "bad"} title={chain.intact ? `Audit chain intact — ${chain.entries} entries` : `Audit chain broken at entry ${chain.first_broken_id}`}>
          Every change to the ledger is written to an append-only log in which each entry seals the one before it with SHA-256. Head <span className="mono">{chain.head.slice(0, 16)}…</span>{" "}
          <button className="btn ghost sm" onClick={() => void reload()}>
            Verify again
          </button>
        </Banner>
      )}
      <div className="card">
        <div className="tbl-wrap" style={{ maxHeight: "calc(100vh - 330px)" }}>
          <table className="tbl">
            <thead>
              <tr>
                <th>#</th>
                <th>When</th>
                <th>Action</th>
                <th>Details</th>
                <th>Hash</th>
              </tr>
            </thead>
            <tbody>
              {(rows ?? []).map((r) => (
                <tr key={r.id}>
                  <td className="muted">{r.id}</td>
                  <td className="small nowrap">{dateTime(r.at)}</td>
                  <td>
                    <Pill tone="outline">{r.action}</Pill>
                  </td>
                  <td className="small mono" style={{ maxWidth: 420, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {Object.entries(r.details)
                      .map(([k, v]) => `${k}=${typeof v === "object" ? JSON.stringify(v) : String(v)}`)
                      .join("  ")}
                  </td>
                  <td className="mono tiny muted">{r.hash.slice(0, 12)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

function AboutTab() {
  const { info, season } = useApp();
  const b = info.build;
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <Card title="Sangbook">
        <dl className="kv">
          <dt>Version</dt>
          <dd className="mono">{b.version}</dd>
          <dt>Build</dt>
          <dd className="mono">
            {b.build_number} · {b.channel}
          </dd>
          <dt>Commit</dt>
          <dd className="mono">{b.commit}</dd>
          <dt>Built</dt>
          <dd>{b.build_date}</dd>
          <dt>Full version</dt>
          <dd className="mono small">{b.full}</dd>
          <dt>Platform</dt>
          <dd>
            {info.os} / {info.arch} · {info.shell}
          </dd>
          <dt>Ledger folder</dt>
          <dd className="mono small">{info.data_dir}</dd>
          <dt>State rules</dt>
          <dd>
            {info.states} states · {season?.state} v{season?.rules_version}
          </dd>
        </dl>
      </Card>
      <Card title="Licenses">
        <div className="stack small ink2">
          <p>Sangbook is free software under the GNU General Public License v3.0 or later. State rules and form layouts are open data under the Apache License 2.0, so state programs can correct and redistribute them.</p>
          <p>Sangbook helps you keep records; it is not legal advice and is not issued by any state agency. Always confirm season dates and requirements with your state's ginseng program.</p>
          <p>
            Source and releases:{" "}
            <a href="https://github.com/lobojoel2003/Sangbook" target="_blank" rel="noreferrer">
              github.com/lobojoel2003/Sangbook
            </a>
          </p>
          <p>Fonts: Inter and Fraunces (SIL Open Font License). Icons: Lucide (ISC).</p>
        </div>
      </Card>
    </div>
  );
}
