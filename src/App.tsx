import { BarChart3, BookOpenText, Boxes, CalendarClock, Home, Lock, MessageSquare, Receipt, Scale, Settings as SettingsIcon, ShoppingBasket, Users, Wifi, WifiOff } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { call, onLocked } from "./api";
import { LogoMark } from "./components/Logo";
import { Spinner, ToastProvider } from "./components/ui";
import { Ctx, type AppCtx, type Nav, type View } from "./context";
import { date, relativeDays } from "./format";
import { useIdle, useInterval, useOnline } from "./hooks";
import type { AppInfo, DealerProfile, Preferences, ScaleStatus, SeasonInfo } from "./types";
import Batches from "./views/Batches";
import BuyingTable from "./views/BuyingTable";
import Dashboard from "./views/Dashboard";
import Diggers from "./views/Diggers";
import Ledger from "./views/Ledger";
import Reports from "./views/Reports";
import Sales from "./views/Sales";
import Settings from "./views/Settings";
import Setup from "./views/Setup";
import Unlock from "./views/Unlock";

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  const boot = useCallback(async () => {
    try {
      setInfo(await call<AppInfo>("app_info"));
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void boot();
    return onLocked(() => void boot());
  }, [boot]);

  return (
    <ToastProvider>
      {error ? (
        <div className="auth-panel" style={{ height: "100%" }}>
          <div className="auth-card stack">
            <h2>Sangbook could not start</h2>
            <p className="muted">{error}</p>
            <button className="btn" onClick={boot}>
              Try again
            </button>
          </div>
        </div>
      ) : !info ? (
        <div className="auth-panel" style={{ height: "100%" }}>
          <Spinner />
        </div>
      ) : !info.ledger_exists ? (
        <Setup info={info} onDone={boot} />
      ) : !info.unlocked ? (
        <Unlock info={info} onDone={boot} />
      ) : (
        <Shell info={info} onLocked={boot} />
      )}
    </ToastProvider>
  );
}

const NAV: { view: View; label: string; icon: typeof Home }[] = [
  { view: "home", label: "Overview", icon: Home },
  { view: "buy", label: "Buying table", icon: ShoppingBasket },
  { view: "ledger", label: "Ledger", icon: BookOpenText },
  { view: "diggers", label: "Diggers", icon: Users },
  { view: "batches", label: "Certification", icon: Boxes },
  { view: "sales", label: "Sales", icon: Receipt },
  { view: "reports", label: "Reports", icon: BarChart3 },
];

function Shell({ info, onLocked }: { info: AppInfo; onLocked: () => void }) {
  const [nav, setNav] = useState<Nav>({ view: "home", params: {} });
  const [season, setSeason] = useState<SeasonInfo | null>(null);
  const [dealer, setDealer] = useState<DealerProfile | null>(null);
  const [prefs, setPrefs] = useState<Preferences | null>(null);
  const [tick, setTick] = useState(0);
  const [scale, setScale] = useState<ScaleStatus | null>(null);
  const [outbox, setOutbox] = useState(0);
  const online = useOnline();

  const refresh = useCallback(async () => {
    const [s, d, p] = await Promise.all([call<SeasonInfo>("season_info"), call<DealerProfile>("dealer_get"), call<Preferences>("preferences_get")]);
    setSeason(s);
    setDealer(d);
    setPrefs(p);
  }, []);

  const pollStatus = useCallback(async () => {
    try {
      const [sc, ob] = await Promise.all([call<ScaleStatus>("scale_status"), call<unknown[]>("outbox_list", { pending: true })]);
      setScale(sc);
      setOutbox(ob.length);
    } catch {
      /* locked or transient */
    }
  }, []);

  useEffect(() => {
    void refresh();
    void pollStatus();
  }, [refresh, pollStatus, tick]);
  useInterval(pollStatus, 4000);

  const lock = useCallback(async () => {
    await call("lock").catch(() => {});
    onLocked();
  }, [onLocked]);
  useIdle(prefs?.auto_lock_minutes ?? 0, () => void lock());

  const ctx: AppCtx = useMemo(
    () => ({
      info,
      season,
      dealer,
      prefs,
      nav,
      navigate: (view, params = {}) => setNav({ view, params }),
      refresh,
      lock,
      bump: () => setTick((t) => t + 1),
      tick,
      chips: <DeadlineChip season={season} />,
    }),
    [info, season, dealer, prefs, nav, refresh, lock, tick],
  );

  const View = { home: Dashboard, buy: BuyingTable, ledger: Ledger, diggers: Diggers, batches: Batches, sales: Sales, reports: Reports, settings: Settings }[nav.view];

  return (
    <Ctx.Provider value={ctx}>
      <div className="shell">
        <aside className="sidebar no-print">
          <div className="brand">
            <LogoMark />
            <div>
              <div className="name">Sangbook</div>
              <div className="sub">Ginseng dealer ledger</div>
            </div>
          </div>
          <nav className="nav" aria-label="Main">
            {NAV.map(({ view, label, icon: Icon }) => (
              <button key={view} className={nav.view === view ? "active" : undefined} onClick={() => setNav({ view, params: {} })} aria-current={nav.view === view ? "page" : undefined}>
                <Icon size={18} />
                {label}
              </button>
            ))}
            <div className="nav-sep" />
            <button className={nav.view === "settings" ? "active" : undefined} onClick={() => setNav({ view: "settings", params: {} })}>
              <SettingsIcon size={18} />
              Settings
            </button>
          </nav>
          <div className="sidebar-foot">
            <StatusList scale={scale} outbox={outbox} online={online} onOpen={(tab) => setNav({ view: "settings", params: { tab } })} />
            {season && (
              <div className="season-card">
                <div className="lbl">
                  {season.state_name} · season
                </div>
                <div className="val">{season.season_label}</div>
                <div className="window-dots">
                  <span title={season.green.label}>
                    <i className={`dot ${season.green.open ? "on" : "off"}`} />
                    Green
                  </span>
                  <span title={season.dry.label}>
                    <i className={`dot ${season.dry.open ? "on" : "off"}`} />
                    Dry
                  </span>
                  <span title={season.harvest.label}>
                    <i className={`dot ${season.harvest.open ? "on" : "off"}`} />
                    Digging
                  </span>
                </div>
              </div>
            )}
            <button className="lock-btn" onClick={lock}>
              <Lock size={16} /> Lock ledger
            </button>
          </div>
        </aside>
        <div className="main">
          {!online && (
            <div className="offline-bar no-print">
              <WifiOff size={14} /> Working offline. Everything is saved on this computer; texted receipts will send when you are back online.
            </div>
          )}
          <View key={nav.view} />
        </div>
      </div>
    </Ctx.Provider>
  );
}

function DeadlineChip({ season }: { season: SeasonInfo | null }) {
  const next = season?.deadlines[0];
  if (!next || next.days > 45) return null;
  return (
    <div className="chips no-print">
      <span className="chip" title={`${next.label}: ${date(next.date)}`}>
        <CalendarClock size={14} /> {next.label} {relativeDays(next.days)}
      </span>
    </div>
  );
}

function StatusList({ scale, outbox, online, onOpen }: { scale: ScaleStatus | null; outbox: number; online: boolean; onOpen: (tab: string) => void }) {
  const scaleLabel = !scale || scale.mode === "manual" ? "Weights typed by hand" : scale.connected ? (scale.mode === "simulated" ? "Training scale" : "Scale connected") : "Scale offline";
  return (
    <div className="status-list" aria-label="Status">
      <button className="status-row" onClick={() => onOpen("scale")} title={scale?.error ?? scale?.port ?? undefined}>
        <Scale size={15} />
        <span className="grow">{scaleLabel}</span>
        <i className={`dot ${scale?.connected ? "on" : "off"}`} />
      </button>
      <button className="status-row" onClick={() => onOpen("receipts")}>
        <MessageSquare size={15} />
        <span className="grow">{outbox > 0 ? `${outbox} text${outbox === 1 ? "" : "s"} queued` : "No texts waiting"}</span>
      </button>
      <div className="status-row" style={{ cursor: "default" }} title={online ? "Online" : "Offline: the ledger works without a connection"}>
        {online ? <Wifi size={15} /> : <WifiOff size={15} />}
        <span className="grow">{online ? "Online" : "Offline"}</span>
        <i className={`dot ${online ? "on" : "off"}`} />
      </div>
    </div>
  );
}
