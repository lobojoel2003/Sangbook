import type { ReactNode } from "react";
import { useApp } from "../context";

export function Page({ title, subtitle, actions, children, flush }: { title: ReactNode; subtitle?: ReactNode; actions?: ReactNode; children: ReactNode; flush?: boolean }) {
  const { chips } = useApp();
  return (
    <>
      <header className="topbar no-print">
        <div style={{ minWidth: 0 }}>
          <h1>{title}</h1>
          {subtitle && <div className="subtitle">{subtitle}</div>}
        </div>
        <div className="spacer" />
        {chips}
        {actions && <div className="row">{actions}</div>}
      </header>
      <div className={["content", flush && "flush"].filter(Boolean).join(" ")}>{children}</div>
    </>
  );
}
