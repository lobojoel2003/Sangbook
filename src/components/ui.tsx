import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";

export function Button({ variant = "default", size, block, icon, children, ...rest }: { variant?: "default" | "primary" | "danger" | "ghost"; size?: "sm" | "lg" | "xl"; block?: boolean; icon?: ReactNode } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  const cls = ["btn", variant !== "default" && variant, size, block && "block", rest.className].filter(Boolean).join(" ");
  return (
    <button type="button" {...rest} className={cls}>
      {icon}
      {children}
    </button>
  );
}

export function Field({ label, hint, error, children, className }: { label?: ReactNode; hint?: ReactNode; error?: string | null; children: ReactNode; className?: string }) {
  return (
    <div className={["field", className].filter(Boolean).join(" ")}>
      {label && <label>{label}</label>}
      {children}
      {error ? <span className="err">{error}</span> : hint ? <span className="hint">{hint}</span> : null}
    </div>
  );
}

export function Input({ className, invalid, ...rest }: React.InputHTMLAttributes<HTMLInputElement> & { invalid?: boolean }) {
  return <input {...rest} className={["input", invalid && "invalid", className].filter(Boolean).join(" ")} />;
}

export function Select({ className, children, ...rest }: React.SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <select {...rest} className={["select", className].filter(Boolean).join(" ")}>
      {children}
    </select>
  );
}

export function Textarea({ className, ...rest }: React.TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea {...rest} className={["textarea", className].filter(Boolean).join(" ")} />;
}

export function Check({ checked, onChange, children, disabled }: { checked: boolean; onChange: (v: boolean) => void; children: ReactNode; disabled?: boolean }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>{children}</span>
    </label>
  );
}

export function Seg<T extends string>({ value, options, onChange, size, ariaLabel, full }: { value: T; options: { value: T; label: ReactNode; className?: string }[]; onChange: (v: T) => void; size?: "lg"; ariaLabel?: string; full?: boolean }) {
  return (
    <div className={["seg", size, full && "full"].filter(Boolean).join(" ")} role="radiogroup" aria-label={ariaLabel}>
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={value === o.value} className={[value === o.value && "on", o.className].filter(Boolean).join(" ")} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Pill({ tone, children, title }: { tone?: "green" | "dry" | "ok" | "warn" | "bad" | "info" | "dark" | "outline"; children: ReactNode; title?: string }) {
  return (
    <span className={["pill", tone].filter(Boolean).join(" ")} title={title}>
      {children}
    </span>
  );
}

export function Card({ title, actions, children, pad, className, icon }: { title?: ReactNode; actions?: ReactNode; children: ReactNode; pad?: boolean; className?: string; icon?: ReactNode }) {
  return (
    <section className={["card", className].filter(Boolean).join(" ")}>
      {title && (
        <div className="card-h">
          {icon}
          <h3>{title}</h3>
          <div className="spacer" />
          {actions}
        </div>
      )}
      <div className={pad === false ? undefined : "card-b"}>{children}</div>
    </section>
  );
}

export function Stat({ k, v, s, icon, className }: { k: ReactNode; v: ReactNode; s?: ReactNode; icon?: ReactNode; className?: string }) {
  return (
    <div className={["card stat", className].filter(Boolean).join(" ")}>
      <div className="k">
        {icon}
        {k}
      </div>
      <div className="v">{v}</div>
      {s && <div className="s">{s}</div>}
    </div>
  );
}

export function Empty({ icon, title, children, action }: { icon: ReactNode; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty">
      <div className="ic">{icon}</div>
      <h4>{title}</h4>
      {children && <p>{children}</p>}
      {action && <div style={{ marginTop: 14 }}>{action}</div>}
    </div>
  );
}

export function Banner({ tone, children, title }: { tone: "info" | "warn" | "bad" | "ok"; children: ReactNode; title?: ReactNode }) {
  const Icon = tone === "bad" ? XCircle : tone === "warn" ? AlertTriangle : tone === "ok" ? CheckCircle2 : Info;
  return (
    <div className={`banner ${tone}`} role={tone === "bad" ? "alert" : undefined}>
      <Icon size={17} />
      <div>
        {title && <div style={{ fontWeight: 650, marginBottom: 2 }}>{title}</div>}
        {children}
      </div>
    </div>
  );
}

export function Spinner() {
  return <span className="spinner" role="status" aria-label="Loading" />;
}

export function Modal({ title, subtitle, children, footer, onClose, wide }: { title: ReactNode; subtitle?: ReactNode; children: ReactNode; footer?: ReactNode; onClose: () => void; wide?: boolean }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={["modal", wide && "wide"].filter(Boolean).join(" ")} role="dialog" aria-modal="true">
        <div className="modal-h">
          <div className="grow">
            <h2>{title}</h2>
            {subtitle && <p>{subtitle}</p>}
          </div>
          <button className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={18} />
          </button>
        </div>
        <div className="modal-b">{children}</div>
        {footer && <div className="modal-f">{footer}</div>}
      </div>
    </div>
  );
}

export function Drawer({ title, subtitle, children, footer, onClose, head }: { title: ReactNode; subtitle?: ReactNode; children: ReactNode; footer?: ReactNode; onClose: () => void; head?: ReactNode }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="drawer-wrap" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <aside className="drawer" role="dialog" aria-modal="true">
        <div className="drawer-h">
          {head}
          <div className="grow">
            <h2>{title}</h2>
            {subtitle && <div className="muted">{subtitle}</div>}
          </div>
          <button className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={18} />
          </button>
        </div>
        <div className="drawer-b">{children}</div>
        {footer && <div className="drawer-f">{footer}</div>}
      </aside>
    </div>
  );
}

export function Tabs<T extends string>({ value, tabs, onChange }: { value: T; tabs: { value: T; label: ReactNode }[]; onChange: (v: T) => void }) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((t) => (
        <button key={t.value} role="tab" aria-selected={value === t.value} className={value === t.value ? "on" : undefined} onClick={() => onChange(t.value)}>
          {t.label}
        </button>
      ))}
    </div>
  );
}

// ----- toasts -------------------------------------------------------------

interface Toast {
  id: number;
  title: string;
  detail?: string;
  tone: "ok" | "bad";
}
const ToastCtx = createContext<(title: string, detail?: string, tone?: "ok" | "bad") => void>(() => {});

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<Toast[]>([]);
  const seq = useRef(0);
  const push = useCallback((title: string, detail?: string, tone: "ok" | "bad" = "ok") => {
    const id = ++seq.current;
    setItems((x) => [...x, { id, title, detail, tone }]);
    setTimeout(() => setItems((x) => x.filter((t) => t.id !== id)), tone === "bad" ? 7000 : 4200);
  }, []);
  return (
    <ToastCtx.Provider value={push}>
      {children}
      <div className="toasts" aria-live="polite">
        {items.map((t) => (
          <div key={t.id} className={`toast ${t.tone === "bad" ? "bad" : ""}`}>
            {t.tone === "bad" ? <XCircle size={18} color="#ff9b91" /> : <CheckCircle2 size={18} color="#8fe0b6" />}
            <div>
              <div className="t">{t.title}</div>
              {t.detail && <div className="d">{t.detail}</div>}
            </div>
          </div>
        ))}
      </div>
    </ToastCtx.Provider>
  );
}

export const useToast = () => useContext(ToastCtx);
