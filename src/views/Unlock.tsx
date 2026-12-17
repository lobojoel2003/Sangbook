import { KeyRound, LockOpen } from "lucide-react";
import { useState } from "react";
import { call } from "../api";
import { Banner, Button, Field, Input } from "../components/ui";
import type { AppInfo } from "../types";
import { AuthArt } from "./AuthArt";

export default function Unlock({ info, onDone }: { info: AppInfo; onDone: () => void }) {
  const [secret, setSecret] = useState("");
  const [useRecovery, setUseRecovery] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function unlock(e?: React.FormEvent) {
    e?.preventDefault();
    if (!secret) return;
    setBusy(true);
    setError(null);
    try {
      await call("unlock", { secret });
      onDone();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  }

  return (
    <div className="auth">
      <AuthArt info={info} />
      <div className="auth-panel">
        <form className="auth-card stack loose" onSubmit={unlock}>
          <div>
            <h2>Welcome back</h2>
            <p className="muted" style={{ marginTop: 6 }}>Your ledger is encrypted on this computer. Unlock it to start buying.</p>
          </div>
          <Field label={useRecovery ? "Recovery key" : "Passphrase"} hint={useRecovery ? "The 32-character key you wrote down at setup. Dashes and spaces are optional." : undefined}>
            <Input
              type={useRecovery ? "text" : "password"}
              className={useRecovery ? "lg mono" : "lg"}
              autoFocus
              value={secret}
              onChange={(e) => setSecret(e.target.value)}
              autoComplete={useRecovery ? "off" : "current-password"}
              aria-label={useRecovery ? "Recovery key" : "Passphrase"}
              placeholder={useRecovery ? "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" : undefined}
            />
          </Field>
          {error && <Banner tone="bad">{error}</Banner>}
          <Button type="submit" variant="primary" size="lg" block disabled={!secret || busy} icon={<LockOpen size={18} />}>
            {busy ? "Unlocking…" : "Unlock ledger"}
          </Button>
          <button
            type="button"
            className="btn ghost sm"
            style={{ alignSelf: "center" }}
            onClick={() => {
              setUseRecovery((v) => !v);
              setSecret("");
              setError(null);
            }}
          >
            <KeyRound size={15} /> {useRecovery ? "Use my passphrase instead" : "Forgot the passphrase? Use the recovery key"}
          </button>
          <p className="tiny muted" style={{ textAlign: "center" }}>
            Ledger folder: <span className="mono">{info.data_dir}</span>
          </p>
        </form>
      </div>
    </div>
  );
}
