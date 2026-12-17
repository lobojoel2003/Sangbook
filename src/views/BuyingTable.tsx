import { CheckCircle2, CircleSlash, Edit3, FileText, IdCard, MapPin, MessageSquare, Plus, Printer, RotateCcw, ScanLine, Search, Sprout, UserPlus, Weight } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { call } from "../api";
import { DiggerForm } from "../components/DiggerForm";
import { AllClear, Findings } from "../components/Findings";
import { Page } from "../components/Page";
import { PermissionForm } from "../components/PermissionForm";
import { ReceiptPrint, ReceiptView } from "../components/ReceiptView";
import { Banner, Button, Card, Check, Field, Input, Modal, Pill, Seg, Select, Textarea, useToast } from "../components/ui";
import { useApp } from "../context";
import { address, date, fromMg, fullName, initials, lb, money, MONTH_NAMES, parseMoney, toMg, totalCents, weight } from "../format";
import { useDebounced, useInterval } from "../hooks";
import { exportFile, printReceipt } from "../platform";
import type { CheckResult, Condition, Digger, DiggerRow, LandKind, Override, Permission, Purchase, Receipt, RootType, ScaleStatus, WeightUnit } from "../types";

const SAMPLE_SCAN =
  "@\n\u001e\rANSI 636046080002DL00410278ZK03190008DLDAQK52918466\nDCSMCINTOSH\nDDEN\nDACDARLA\nDDFN\nDADJEAN\nDDGN\nDCAD\nDCBNONE\nDCDNONE\nDBD03112024\nDBB07221979\nDBA07222032\nDBC2\nDAU064 in\nDAYGRN\nDAG418 CANEY FORK RD\nDAIHINDMAN\nDAJKY\nDAK418220000  \nDCF2024031100417\nDCGUSA\nDDAF\nDDB12102018\rZKZKA\r";

interface Form {
  condition: Condition;
  root_type: RootType;
  harvest_state: string;
  harvest_county: string;
  harvest_year: number;
  harvest_month: number | null;
  land_kind: LandKind;
  permission_id: number | null;
  weight_mg: number;
  weight_source: "scale" | "manual";
  scale_raw: string | null;
  scale_stable: boolean | null;
  price: string;
  priceTouched: boolean;
  attested: boolean;
  origin_certificate: string;
  notes: string;
}

function centsText(c: number | null | undefined) {
  return c == null ? "" : (c / 100).toFixed(2);
}

export default function BuyingTable() {
  const { season, prefs, info, bump, navigate } = useApp();
  const toast = useToast();
  const [digger, setDigger] = useState<Digger | null>(null);
  const [perms, setPerms] = useState<Permission[]>([]);
  const [overrides, setOverrides] = useState<Override[]>([]);
  const [check, setCheck] = useState<CheckResult | null>(null);
  const [checking, setChecking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<{ purchase: Purchase; receipt: Receipt } | null>(null);
  const [editDigger, setEditDigger] = useState<Digger | "new" | null>(null);
  const [addPermission, setAddPermission] = useState(false);

  const fresh = useCallback(
    (prev?: Form): Form => ({
      condition: prev?.condition ?? "green",
      root_type: "wild",
      harvest_state: season?.state ?? "",
      harvest_county: "",
      harvest_year: season?.season ?? new Date().getFullYear(),
      harvest_month: season?.harvest.open ? Number(season.today.slice(5, 7)) : null,
      land_kind: "private",
      permission_id: null,
      weight_mg: 0,
      weight_source: "scale",
      scale_raw: null,
      scale_stable: null,
      price: centsText(prev?.condition === "dry" ? prefs?.default_dry_price_cents : prefs?.default_green_price_cents),
      priceTouched: false,
      attested: false,
      origin_certificate: "",
      notes: "",
    }),
    [season, prefs],
  );
  const [f, setF] = useState<Form>(() => fresh());
  useEffect(() => setF((x) => (x.harvest_state ? x : fresh())), [fresh]);
  const set = <K extends keyof Form>(k: K, v: Form[K]) => setF((x) => ({ ...x, [k]: v }));

  const loadDigger = useCallback(async (id: number) => {
    const res = await call<{ digger: Digger; permissions: Permission[] }>("digger_get", { id });
    setDigger(res.digger);
    const active = res.permissions.filter((p) => !p.revoked);
    setPerms(active);
    setF((x) => {
      const first = active[0];
      return {
        ...x,
        permission_id: first && first.kind !== "own" ? first.id : null,
        land_kind: first ? first.kind : "private",
        harvest_county: x.harvest_county || first?.county || res.digger.county || "",
      };
    });
    setOverrides([]);
  }, []);

  // ----- compliance check (live) ---------------------------------------
  const draft = useMemo(() => {
    if (!digger) return null;
    return {
      digger_id: digger.id,
      harvest_state: f.harvest_state,
      harvest_county: f.harvest_county || null,
      harvest_year: f.harvest_year,
      harvest_month: f.harvest_month,
      land_kind: f.land_kind,
      permission_id: f.land_kind === "own" ? null : f.permission_id,
      condition: f.condition,
      root_type: f.root_type,
      weight_mg: f.weight_mg,
      weight_source: f.weight_source,
      scale_raw: f.scale_raw,
      scale_stable: f.scale_stable,
      price_per_lb_cents: parseMoney(f.price),
      attested: f.attested,
      origin_certificate: f.origin_certificate || null,
      notes: f.notes || null,
    };
  }, [digger, f]);
  const debounced = useDebounced(draft, 180);
  useEffect(() => {
    if (!debounced) {
      setCheck(null);
      return;
    }
    let live = true;
    setChecking(true);
    call<CheckResult>("purchase_check", { draft: debounced, overrides })
      .then((r) => live && setCheck(r))
      .catch((e) => live && setError(e.message))
      .finally(() => live && setChecking(false));
    return () => {
      live = false;
    };
  }, [debounced, overrides]);

  const total = totalCents(f.weight_mg, parseMoney(f.price));
  const unresolved = check ? check.findings.filter((x) => x.severity === "block" && !(x.overridable && overrides.some((o) => o.code === x.code && o.reason.trim().length >= 5))).length : 1;
  const canRecord = !!digger && !!check && unresolved === 0 && f.weight_mg > 0 && !busy && !checking;

  async function record() {
    if (!draft) return;
    setBusy(true);
    setError(null);
    try {
      const purchase = await call<Purchase>("purchase_create", { draft, overrides });
      const receipt = await call<Receipt>("receipt_get", { id: purchase.id });
      setDone({ purchase, receipt });
      bump();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  function nextDigger() {
    setDone(null);
    setDigger(null);
    setPerms([]);
    setOverrides([]);
    setCheck(null);
    setF((x) => fresh(x));
  }

  if (!season) return <Page title="Buying table">{null}</Page>;
  const closed = !season.green.open && !season.dry.open;

  return (
    <Page
      title="Buying table"
      subtitle={`${season.state_name} rules v${season.rules_version} · ${check?.serial_preview ? `next form ${check.serial_preview}` : season.serial_source === "state_issued" ? "state-issued form numbers" : "automatic record numbers"}`}
      actions={
        digger && (
          <Button variant="ghost" icon={<RotateCcw size={16} />} onClick={nextDigger}>
            Start over
          </Button>
        )
      }
    >
      {closed && (
        <div style={{ marginBottom: 16 }}>
          <Banner tone="warn" title="The buying season is closed">
            {season.state_name} dealers may buy green roots {season.green.label} and dry roots {season.dry.label}. Purchases recorded now will be blocked.
          </Banner>
        </div>
      )}
      <div className="buy">
        {/* ---------------- seller & origin ---------------- */}
        <div className="col">
          <Card title="Seller" icon={<IdCard size={17} className="muted" />} actions={digger && <Button size="sm" variant="ghost" onClick={() => setEditDigger(digger)}><Edit3 size={14} /> Edit</Button>}>
            {digger ? (
              <SellerCard digger={digger} season={check?.digger_totals ?? null} onChange={nextDigger} />
            ) : (
              <SellerPicker
                sample={info.shell === "bridge" ? SAMPLE_SCAN : null}
                onPicked={(id) => void loadDigger(id)}
                onScanned={(d, created) => {
                  toast(created ? "New digger added from the ID" : `Welcome back, ${d.first_name}`, created ? "Check the details against the card." : undefined);
                  void loadDigger(d.id);
                }}
                onNew={() => setEditDigger("new")}
              />
            )}
          </Card>

          <Card title="Where it was dug" icon={<MapPin size={17} className="muted" />}>
            <div className="stack">
              <Seg
                value={f.land_kind}
                onChange={(v) => {
                  set("land_kind", v);
                  const match = perms.find((p) => p.kind === v);
                  set("permission_id", v === "own" ? null : (match?.id ?? null));
                }}
                options={[
                  { value: "private", label: "Landowner" },
                  { value: "own", label: "Own land" },
                  { value: "public", label: "Permit" },
                ]}
                ariaLabel="Land"
                full
              />
              {f.land_kind !== "own" && (
                <Field label={f.land_kind === "public" ? "Permit" : "Landowner permission"}>
                  <div className="row">
                    <Select className="grow" value={f.permission_id ?? ""} onChange={(e) => set("permission_id", e.target.value ? Number(e.target.value) : null)} disabled={!digger}>
                      <option value="">{digger ? (perms.filter((p) => p.kind === f.land_kind).length ? "Choose…" : "None on file") : "Choose a seller first"}</option>
                      {perms
                        .filter((p) => p.kind === f.land_kind)
                        .map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.kind === "public" ? `Permit ${p.permit_no}` : p.landowner_name} {p.county ? `· ${p.county}` : ""} {p.valid_to ? `· to ${date(p.valid_to)}` : ""}
                          </option>
                        ))}
                    </Select>
                    <Button icon={<Plus size={15} />} disabled={!digger} onClick={() => setAddPermission(true)} aria-label="Add permission">
                      Add
                    </Button>
                  </div>
                </Field>
              )}
              <div className="grid2">
                <Field label="State dug">
                  <Input value={f.harvest_state} maxLength={2} onChange={(e) => set("harvest_state", e.target.value.toUpperCase())} />
                </Field>
                <Field label="County dug">
                  {f.harvest_state === season.state && season.counties.length > 0 ? (
                    <Select value={f.harvest_county} onChange={(e) => set("harvest_county", e.target.value)} aria-label="County dug">
                      <option value="">Choose…</option>
                      {season.counties.map((c) => (
                        <option key={c}>{c}</option>
                      ))}
                    </Select>
                  ) : (
                    <Input value={f.harvest_county} onChange={(e) => set("harvest_county", e.target.value)} />
                  )}
                </Field>
                <Field label="Harvest year">
                  <Input type="number" value={f.harvest_year} onChange={(e) => set("harvest_year", Number(e.target.value))} />
                </Field>
                <Field label="Month dug">
                  <Select value={f.harvest_month ?? ""} onChange={(e) => set("harvest_month", e.target.value ? Number(e.target.value) : null)}>
                    <option value="">—</option>
                    {MONTH_NAMES.map((m, i) => (
                      <option key={m} value={i + 1}>
                        {m}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>
              {f.harvest_state && f.harvest_state !== season.state && (
                <Field label={`${f.harvest_state} certificate of origin`} hint="Roots dug in another state must be certified by that state.">
                  <Input className="mono" value={f.origin_certificate} onChange={(e) => set("origin_certificate", e.target.value)} />
                </Field>
              )}
            </div>
          </Card>
        </div>

        {/* ---------------- roots, weight, price ---------------- */}
        <div className="col">
          <Card title="Roots" icon={<Sprout size={17} className="muted" />}>
            <div className="row wrap">
              <Seg
                size="lg"
                value={f.condition}
                ariaLabel="Condition"
                onChange={(v) =>
                  setF((x) => ({
                    ...x,
                    condition: v,
                    price: x.priceTouched ? x.price : centsText(v === "dry" ? prefs?.default_dry_price_cents : prefs?.default_green_price_cents),
                  }))
                }
                options={[
                  { value: "green", label: <><i className={`dot ${season.green.open ? "on" : "off"}`} />Green</>, className: "green" },
                  { value: "dry", label: <><i className={`dot ${season.dry.open ? "on" : "off"}`} />Dry</>, className: "dry" },
                ]}
              />
              <Select style={{ width: 170 }} value={f.root_type} onChange={(e) => set("root_type", e.target.value as RootType)} aria-label="Root type">
                <option value="wild">Wild</option>
                <option value="wild_simulated">Wild-simulated</option>
                <option value="woodsgrown">Woodsgrown</option>
                <option value="cultivated">Cultivated</option>
              </Select>
            </div>
          </Card>

          <WeighPanel
            weightMg={f.weight_mg}
            source={f.weight_source}
            stable={f.scale_stable}
            onCapture={(mg, raw, stable) => setF((x) => ({ ...x, weight_mg: mg, weight_source: "scale", scale_raw: raw, scale_stable: stable }))}
            onManual={(mg) => setF((x) => ({ ...x, weight_mg: mg, weight_source: "manual", scale_raw: null, scale_stable: null }))}
          />

          <div className="card pad">
            <div className="total-card">
              <Field label="Price per pound" className="grow">
                <div className="input-affix">
                  <span className="affix">$</span>
                  <Input className="lg" inputMode="decimal" value={f.price} onChange={(e) => setF((x) => ({ ...x, price: e.target.value, priceTouched: true }))} aria-label="Price per pound" invalid={!!f.price && parseMoney(f.price) == null} />
                  <span className="suffix">/ lb</span>
                </div>
              </Field>
              <div style={{ textAlign: "right" }}>
                <div className="label">Total to pay</div>
                <div className="amount" data-testid="total">{money(total)}</div>
              </div>
            </div>
          </div>

          <Card title="Seller's statement">
            <div className="stack">
              <Check checked={f.attested} onChange={(v) => set("attested", v)}>
                The seller confirms these roots were dug lawfully, with permission, in season, from plants at least {season.plant.min_age_years} years old with {season.plant.min_prongs} or more prongs{season.plant.plant_seeds ? ", and that the berries were planted" : ""}.
              </Check>
              <Textarea placeholder="Notes (optional)" value={f.notes} onChange={(e) => set("notes", e.target.value)} style={{ minHeight: 56 }} />
            </div>
          </Card>
        </div>

        {/* ---------------- checks & record ---------------- */}
        <div className="col checks">
          <Card title="Checks" icon={<CheckCircle2 size={17} className="muted" />} actions={checking ? <span className="spinner" /> : check && <Pill tone={unresolved ? "bad" : "ok"}>{unresolved ? `${unresolved} to resolve` : "Ready"}</Pill>}>
            {!digger ? (
              <div className="checklist">
                <p className="small muted" style={{ marginBottom: 6 }}>Each purchase is checked against the {season.state_name} rules before you pay:</p>
                {["Buying window for green or dry roots", "Seller's photo ID and expiry", season.digger.license_required ? `Digger's ${season.digger.license_label ?? "license"}` : "Harvest year and month", "Landowner permission or permit", "Legal-for-trade scale reading", "Out-of-state certificate of origin"].map((t) => (
                  <div className="it no" key={t}>
                    <CircleSlash size={15} /> {t}
                  </div>
                ))}
              </div>
            ) : check ? (
              <div className="stack">
                {check.findings.filter((x) => x.severity !== "info").length === 0 && <AllClear title="Everything checks out" detail={`This purchase meets the ${season.state_name} rules on file.`} />}
                <Findings findings={check.findings} overrides={overrides} onOverride={(code, reason) => setOverrides((o) => (reason ? [...o.filter((x) => x.code !== code), { code, reason }] : o.filter((x) => x.code !== code)))} />
              </div>
            ) : (
              <span className="spinner" />
            )}
          </Card>
          <div className="card pad stack">
            <div className="row between">
              <span className="muted">{season.serial_source === "state_issued" ? "State form no." : "Record no."}</span>
              <span className="mono" style={{ fontWeight: 700 }}>{check?.serial_preview ?? "—"}</span>
            </div>
            <div className="row between">
              <span className="muted">Weight</span>
              <span>{f.weight_mg ? lb(f.weight_mg) : "—"}</span>
            </div>
            <div className="row between">
              <span className="muted">Total</span>
              <span style={{ fontWeight: 700 }}>{money(total)}</span>
            </div>
            {error && <Banner tone="bad">{error}</Banner>}
            <Button variant="primary" size="xl" block disabled={!canRecord} onClick={record} data-testid="record">
              {busy ? "Recording…" : "Record purchase"}
            </Button>
            <p className="tiny muted" style={{ textAlign: "center" }}>
              Recorded purchases cannot be edited or deleted, only voided with a reason.
            </p>
          </div>
        </div>
      </div>

      {editDigger && (
        <DiggerForm
          initial={editDigger === "new" ? undefined : editDigger}
          defaultState={season.state}
          licenseLabel={season.digger.license_required ? season.digger.license_label : null}
          onClose={() => setEditDigger(null)}
          onSaved={(d) => {
            setEditDigger(null);
            void loadDigger(d.id);
            toast("Digger saved");
          }}
        />
      )}
      {addPermission && digger && (
        <PermissionForm
          diggerId={digger.id}
          state={season.state}
          counties={season.counties}
          season={season.season}
          writtenRequired={season.land.written_permission_required}
          maxDays={season.land.permission_max_days}
          onClose={() => setAddPermission(false)}
          onSaved={(p) => {
            setAddPermission(false);
            setPerms((x) => [p, ...x]);
            setF((x) => ({ ...x, land_kind: p.kind, permission_id: p.kind === "own" ? null : p.id, harvest_county: x.harvest_county || p.county || "" }));
          }}
        />
      )}
      {done && <RecordedModal purchase={done.purchase} receipt={done.receipt} onNext={nextDigger} onLedger={() => navigate("ledger", { purchase: done.purchase.id })} />}
    </Page>
  );
}

function SellerCard({ digger, season, onChange }: { digger: Digger; season: { purchases: number; green_mg: number; dry_mg: number; paid_cents: number } | null; onChange: () => void }) {
  const { season: s } = useApp();
  const expired = digger.id_expires && s && digger.id_expires < s.today;
  return (
    <div className="stack">
      <div className="digger-card">
        <span className="avatar lg">{initials(digger)}</span>
        <div className="grow">
          <div className="nm" data-testid="seller-name">{fullName(digger)}</div>
          <div className="small muted">{address(digger) || "No address on file"}</div>
          <div className="idline">
            {digger.id_number ? <Pill tone={expired ? "bad" : "ok"}>ID {digger.id_state} ••{digger.id_number.slice(-4)} {expired ? "expired" : digger.id_expires ? `to ${date(digger.id_expires)}` : ""}</Pill> : <Pill tone="bad">No photo ID</Pill>}
            {digger.license_no && <Pill tone="info">License {digger.license_no}</Pill>}
          </div>
        </div>
      </div>
      {season && (
        <div className="grid3" style={{ gap: 8 }}>
          <div className="small"><div className="muted">This season</div><strong>{season.purchases} sales</strong></div>
          <div className="small"><div className="muted">Weight</div><strong>{lb(season.green_mg + season.dry_mg, 2)}</strong></div>
          <div className="small"><div className="muted">Paid</div><strong>{money(season.paid_cents)}</strong></div>
        </div>
      )}
      <Button size="sm" variant="ghost" onClick={onChange} style={{ alignSelf: "flex-start" }}>
        Different seller
      </Button>
    </div>
  );
}

function SellerPicker({ onPicked, onScanned, onNew, sample }: { onPicked: (id: number) => void; onScanned: (d: Digger, created: boolean) => void; onNew: () => void; sample: string | null }) {
  const [armed, setArmed] = useState(false);
  const [q, setQ] = useState("");
  const [results, setResults] = useState<DiggerRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const timer = useRef<number | null>(null);
  const dq = useDebounced(q, 150);

  useEffect(() => {
    if (dq.trim().length < 2) {
      setResults([]);
      return;
    }
    void call<DiggerRow[]>("diggers_list", { search: dq }).then((r) => setResults(r.slice(0, 8)));
  }, [dq]);

  const submit = useCallback(
    async (raw: string) => {
      setError(null);
      try {
        const res = await call<{ digger: Digger; created: boolean }>("digger_from_scan", { raw });
        onScanned(res.digger, res.created);
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      }
    },
    [onScanned],
  );

  // A scan starts with "@" when nothing else has focus: catch it automatically.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (e.key === "@" && !["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName)) {
        area.current?.focus();
        setArmed(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="stack">
      <div
        className={`scan-zone ${armed ? "armed" : ""}`}
        onClick={() => {
          area.current?.focus();
          setArmed(true);
        }}
        role="button"
        tabIndex={0}
        aria-label="Scan the digger's ID barcode"
      >
        <div className="ic">
          <ScanLine size={26} />
        </div>
        <h4>{armed ? "Ready — scan the back of the ID" : "Scan the digger's ID"}</h4>
        <p className="small muted">Point the 2D scanner at the barcode on the back of the driver's license or state ID.</p>
        <textarea
          ref={area}
          aria-label="ID scan input"
          onBlur={() => setArmed(false)}
          onChange={(e) => {
            const raw = e.target.value;
            if (timer.current) window.clearTimeout(timer.current);
            timer.current = window.setTimeout(() => {
              e.target.value = "";
              if (raw.trim().length > 20) void submit(raw);
            }, 280);
          }}
        />
      </div>
      {error && <Banner tone="bad">{error}</Banner>}
      <div className="search">
        <Search size={16} />
        <Input placeholder="Or search by name, ID or phone" value={q} onChange={(e) => setQ(e.target.value)} style={{ width: "100%" }} aria-label="Search diggers" />
      </div>
      {results.length > 0 && (
        <div className="search-results">
          {results.map((r) => (
            <button key={r.id} onClick={() => onPicked(r.id)}>
              <span className="avatar">{initials(r)}</span>
              <span className="grow">
                <div style={{ fontWeight: 600 }}>{fullName(r)}</div>
                <div className="small muted">
                  {r.city || "—"} · {r.season_purchases} sales this season
                </div>
              </span>
            </button>
          ))}
        </div>
      )}
      <div className="row">
        <Button size="sm" icon={<UserPlus size={15} />} onClick={onNew}>
          Enter by hand
        </Button>
        {sample && (
          <Button size="sm" variant="ghost" onClick={() => void submit(sample)} data-testid="sample-scan">
            Use a sample ID
          </Button>
        )}
      </div>
    </div>
  );
}

function WeighPanel({ weightMg, source, stable, onCapture, onManual }: { weightMg: number; source: "scale" | "manual"; stable: boolean | null; onCapture: (mg: number, raw: string, stable: boolean) => void; onManual: (mg: number) => void }) {
  const { prefs, navigate } = useApp();
  const [status, setStatus] = useState<ScaleStatus | null>(null);
  const [manual, setManual] = useState(false);
  const [text, setText] = useState("");
  const [unit, setUnit] = useState<WeightUnit>(prefs?.display_unit ?? "lb");
  const [sim, setSim] = useState("0.850");
  const poll = useCallback(() => {
    void call<ScaleStatus>("scale_status").then(setStatus).catch(() => {});
  }, []);
  useEffect(poll, [poll]);
  const live = status && status.mode !== "manual" && status.connected && !manual;
  useInterval(poll, live ? 300 : null);
  useEffect(() => {
    if (status && status.mode === "manual") setManual(true);
  }, [status]);

  const r = status?.reading;
  const showLive = live && r && (source !== "scale" || weightMg === 0 || r.weight_mg !== weightMg);
  const displayMg = live && r ? r.weight_mg : weightMg;
  const unstable = live && r ? r.stability !== "stable" : false;
  return (
    <div className="weigh">
      <div className="hdr">
        <Weight size={15} /> {manual ? "Weight (typed from the scale)" : status?.mode === "simulated" ? "Training scale" : "Legal-for-trade scale"}
        <span className="grow" />
        {live && r && <span className={`stab ${unstable ? "mv" : "ok"}`}>{r.stability === "stable" ? "● Stable" : r.stability === "overload" ? "Overload" : "○ Settling"}</span>}
      </div>
      {manual ? (
        <div className="row" style={{ marginTop: 12 }}>
          <Input
            className="lg"
            inputMode="decimal"
            placeholder="0.000"
            value={text}
            autoFocus
            aria-label="Weight"
            onChange={(e) => {
              setText(e.target.value);
              const v = Number(e.target.value);
              onManual(Number.isFinite(v) && v > 0 ? toMg(v, unit) : 0);
            }}
          />
          <Select style={{ width: 90, height: 46 }} value={unit} onChange={(e) => { const u = e.target.value as WeightUnit; setUnit(u); const v = Number(text); onManual(Number.isFinite(v) && v > 0 ? toMg(v, u) : 0); }} aria-label="Unit">
            <option value="lb">lb</option>
            <option value="oz">oz</option>
            <option value="g">g</option>
          </Select>
        </div>
      ) : (
        <div className={`readout ${unstable ? "unstable" : ""}`} data-testid="scale-readout">
          {fromMg(displayMg, "lb").toFixed(3)}
          <span className="u">lb</span>
        </div>
      )}
      <div className="alt">
        {weightMg > 0 ? `${weight(weightMg, "g")} · ${weight(weightMg, "oz")}` : manual ? "Type the weight shown on your legal-for-trade scale." : status?.error ?? "Place the roots on the scale, wait for Stable, then capture."}
      </div>
      <div className="actions">
        {!manual && (
          <Button className="capture" disabled={!r || r.weight_mg <= 0} onClick={() => r && onCapture(r.weight_mg, r.raw, r.stability === "stable")} data-testid="capture">
            Capture weight
          </Button>
        )}
        {status?.mode === "simulated" && !manual && (
          <>
            <Input style={{ width: 96, height: 36, flex: "none" }} value={sim} onChange={(e) => setSim(e.target.value)} aria-label="Training weight in pounds" />
            <Button onClick={() => void call("scale_simulate", { weight_mg: toMg(Number(sim) || 0, "lb") }).then(poll)}>Place roots</Button>
          </>
        )}
        <span className="grow" />
        {status?.mode !== "manual" && (
          <Button onClick={() => setManual((m) => !m)}>{manual ? "Use the scale" : "Type it in"}</Button>
        )}
        {status?.mode === "manual" && <Button onClick={() => navigate("settings", { tab: "scale" })}>Connect a scale</Button>}
      </div>
      {source === "scale" && weightMg > 0 && !manual && (
        <div className="captured">
          <CheckCircle2 size={16} color={stable ? "#7ee2ad" : "#f3d58a"} /> Captured {lb(weightMg)} {stable ? "(stable)" : "(not stable)"}
          {showLive && <span className="muted">· scale now reads {r ? lb(r.weight_mg) : ""}</span>}
        </div>
      )}
    </div>
  );
}

function RecordedModal({ purchase, receipt, onNext, onLedger }: { purchase: Purchase; receipt: Receipt; onNext: () => void; onLedger: () => void }) {
  const toast = useToast();
  const [phone, setPhone] = useState(purchase.digger.phone ?? "");
  const [sending, setSending] = useState(false);
  async function text() {
    setSending(true);
    try {
      const res = await call<{ message: { status: string }; sms_enabled: boolean }>("receipt_text", { id: purchase.id, phone });
      toast(res.message.status === "sent" ? "Receipt texted" : "Receipt queued", res.message.status === "sent" ? undefined : res.sms_enabled ? "It will send when the connection is back." : "Set up texting in Settings → Receipts to send it.");
    } catch (e) {
      toast("Could not text the receipt", e instanceof Error ? e.message : String(e), "bad");
    } finally {
      setSending(false);
    }
  }
  return (
    <Modal
      wide
      title={`Recorded ${purchase.serial}`}
      subtitle={`${fullName(purchase.digger)} · ${lb(purchase.weight_mg)} ${purchase.condition} · ${money(purchase.total_cents)}`}
      onClose={onNext}
      footer={
        <>
          <Button variant="ghost" onClick={onLedger}>
            Open in ledger
          </Button>
          <div className="grow" />
          <Button variant="primary" size="lg" onClick={onNext} autoFocus>
            Next seller
          </Button>
        </>
      }
    >
      <div className="grid2" style={{ gridTemplateColumns: "340px 1fr", gap: 24, alignItems: "start" }}>
        <ReceiptView r={receipt} />
        <div className="stack loose">
          <Banner tone="ok" title="Saved to the encrypted ledger">
            Verification code <span className="mono">{purchase.verification_code}</span> is printed on the receipt and form.
          </Banner>
          <div className="stack">
            <div className="section-title">Give the seller a receipt</div>
            <Button icon={<Printer size={16} />} onClick={() => void printReceipt()}>
              Print receipt
            </Button>
            <div className="row">
              <Input placeholder="Mobile number" value={phone} onChange={(e) => setPhone(e.target.value)} aria-label="Mobile number" />
              <Button icon={<MessageSquare size={16} />} disabled={!phone || sending} onClick={text}>
                Text it
              </Button>
            </div>
          </div>
          <div className="stack">
            <div className="section-title">State form</div>
            <Button icon={<FileText size={16} />} onClick={() => void exportFile("purchase_form_pdf", { id: purchase.id }, `purchase-${purchase.serial}.pdf`, true)}>
              Print purchase form (all copies)
            </Button>
          </div>
        </div>
      </div>
      <ReceiptPrint r={receipt} />
    </Modal>
  );
}
