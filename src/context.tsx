import { createContext, useContext, type ReactNode } from "react";
import type { AppInfo, DealerProfile, Preferences, SeasonInfo } from "./types";

export type View = "home" | "buy" | "ledger" | "diggers" | "batches" | "sales" | "reports" | "settings";

export interface Nav {
  view: View;
  params: Record<string, string | number | undefined>;
}

export interface AppCtx {
  info: AppInfo;
  season: SeasonInfo | null;
  dealer: DealerProfile | null;
  prefs: Preferences | null;
  nav: Nav;
  navigate: (view: View, params?: Nav["params"]) => void;
  refresh: () => Promise<void>;
  lock: () => Promise<void>;
  bump: () => void;
  tick: number;
  /** Scale, connection and outbox status, shown in every page's top bar. */
  chips: ReactNode;
}

export const Ctx = createContext<AppCtx>(null as unknown as AppCtx);
export const useApp = () => useContext(Ctx);
