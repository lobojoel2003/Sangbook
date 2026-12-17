import { AlertTriangle, Ban, CheckCircle2, Info, ShieldCheck } from "lucide-react";
import { useState } from "react";
import type { Finding, Override } from "../types";
import { Button, Input } from "./ui";

export function Findings({ findings, overrides, onOverride, readOnly }: { findings: Finding[]; overrides: Override[]; onOverride?: (code: string, reason: string | null) => void; readOnly?: boolean }) {
  const [editing, setEditing] = useState<string | null>(null);
  const [reason, setReason] = useState("");
  return (
    <div className="findings" aria-live="polite">
      {findings.map((f) => {
        const ov = overrides.find((o) => o.code === f.code);
        const resolved = f.severity === "block" && !!ov && f.overridable && ov.reason.trim().length >= 5;
        const Icon = resolved ? ShieldCheck : f.severity === "block" ? Ban : f.severity === "warn" ? AlertTriangle : Info;
        return (
          <div key={f.code} className={`finding ${resolved ? "resolved" : f.severity}`} data-code={f.code}>
            <div className="fi">
              <Icon size={15} />
            </div>
            <div className="grow">
              <div className="ft">{f.title}</div>
              {f.detail && <div className="fd">{f.detail}</div>}
              {resolved && <div className="fd" style={{ marginTop: 4 }}>Overridden: “{ov!.reason}”</div>}
              {!readOnly && f.severity === "block" && f.overridable && onOverride && (
                <>
                  {editing === f.code ? (
                    <div className="ov">
                      <Input autoFocus placeholder="Why is this purchase still lawful?" value={reason} onChange={(e) => setReason(e.target.value)} aria-label="Override reason" />
                      <Button
                        size="sm"
                        variant="primary"
                        disabled={reason.trim().length < 5}
                        onClick={() => {
                          onOverride(f.code, reason.trim());
                          setEditing(null);
                        }}
                      >
                        Save
                      </Button>
                    </div>
                  ) : (
                    <div className="ov">
                      {resolved ? (
                        <Button size="sm" variant="ghost" onClick={() => onOverride(f.code, null)}>
                          Remove override
                        </Button>
                      ) : (
                        <Button
                          size="sm"
                          onClick={() => {
                            setEditing(f.code);
                            setReason(ov?.reason ?? "");
                          }}
                        >
                          Override with a reason
                        </Button>
                      )}
                    </div>
                  )}
                </>
              )}
              {!readOnly && f.severity === "block" && !f.overridable && <div className="fd" style={{ marginTop: 4, fontWeight: 600 }}>This must be fixed; it cannot be overridden.</div>}
            </div>
          </div>
        );
      })}
    </div>
  );
}

export function AllClear({ title, detail }: { title: string; detail: string }) {
  return (
    <div className="all-clear">
      <div className="ci">
        <CheckCircle2 size={20} />
      </div>
      <div>
        <div style={{ fontWeight: 700 }}>{title}</div>
        <div className="small">{detail}</div>
      </div>
    </div>
  );
}
