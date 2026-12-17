import { ArrowLeft, ArrowRight, Copy, KeyRound, ShieldCheck, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "../api";
import { Banner, Button, Check, Field, Input, Modal, Pill, Select } from "../components/ui";
import { useToast } from "../components/ui";
import { passphraseScore } from "../format";
import { pickFile } from "../platform";
import type { AppInfo, DealerProfile, RulesSummary } from "../types";
import { AuthArt } from "./AuthArt";

const EMPTY: DealerProfile = { business_name: "", contact_name: "", license_state: "", license_no: "", license_expires: null, street: "", city: "", state: "", zip: "", county: null, phone: null, email: null };

export default function Setup({ info, onDone }: { info: AppInfo; onDone: () => void }) {
  const [step, setStep] = useState(0);
  const [states, setStates] = useState<RulesSummary[]>([]);
  const [dealer, setDealer] = useState<DealerProfile>(EMPTY);
  const [pass, setPass] = useState("");
  const [pass2, setPass2] = useState("");
  const [recovery, setRecovery] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);
  const toast = useToast();

  useEffect(() => {
    void call<RulesSummary[]>("rules_list").then(setStates);
  }, []);

  const set = <K extends keyof DealerProfile>(k: K, v: DealerProfile[K]) => setDealer((d) => ({ ...d, [k]: v }));
  const selected = states.find((s) => s.state === dealer.license_state);
  const score = passphraseScore(pass);

  async function create() {
    setBusy(true);
    setError(null);
    try {
      const res = await call<{ recovery_key: string }>("setup", { passphrase: pass, dealer: { ...dealer, state: dealer.state || dealer.license_state } });
      setRecovery(res.recovery_key);
      setStep(3);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  const canNext = [!!dealer.license_state, dealer.business_name.trim() && dealer.license_no.trim(), pass.length >= 8 && pass === pass2][step];

  return (
    <div className="auth">
      <AuthArt info={info} />
      <div className="auth-panel">
        <div className="auth-card">
          <div className="steps" aria-hidden="true">
            {[0, 1, 2, 3].map((i) => (
              <span key={i} className={i <= step ? "on" : undefined} />
            ))}
          </div>

          {step === 0 && (
            <div className="stack loose">
              <div>
                <h2>Where are you licensed?</h2>
                <p className="muted" style={{ marginTop: 6 }}>
                  Sangbook ships rules for the {states.length || 19} states approved to export wild American ginseng. Your state's rules govern every purchase.
                </p>
              </div>
              <div className="state-grid" role="radiogroup" aria-label="State">
                {states.map((s) => (
                  <button key={s.state} role="radio" aria-checked={dealer.license_state === s.state} className={`state-opt ${dealer.license_state === s.state ? "on" : ""}`} onClick={() => set("license_state", s.state)}>
                    <span className="code">{s.state}</span>
                    <span className="nm">{s.name}</span>
                  </button>
                ))}
              </div>
              {selected && (
                <div className="card pad stack tight" style={{ boxShadow: "none" }}>
                  <div className="row between">
                    <strong>{selected.agency}</strong>
                    <Pill tone={selected.verification === "verified" ? "ok" : "warn"}>{selected.verification === "verified" ? "Verified by state" : "Draft rules"}</Pill>
                  </div>
                  <div className="small ink2">Digging season: {selected.harvest}</div>
                  <div className="small ink2">Buy green: {selected.green_purchase.join("; ")} · Buy dry: {selected.dry_purchase.join("; ")}</div>
                  <div className="small ink2">Keep records {selected.retention_years} years · rules v{selected.version}</div>
                </div>
              )}
              {selected && selected.verification !== "verified" && (
                <Banner tone="info">These rules were compiled from public agency sources and have not yet been confirmed by the state program. Season checks can be overridden with a written reason until they are.</Banner>
              )}
              <button className="btn ghost sm" style={{ alignSelf: "flex-start" }} onClick={() => setRestoring(true)}>
                <Upload size={15} /> Restore an existing ledger from a backup
              </button>
            </div>
          )}

          {step === 1 && (
            <div className="stack loose">
              <div>
                <h2>Your dealer license</h2>
                <p className="muted" style={{ marginTop: 6 }}>Printed on every purchase form, receipt and report.</p>
              </div>
              <div className="grid2">
                <Field label="Business name (as licensed)" className="span2">
                  <Input autoFocus value={dealer.business_name} onChange={(e) => set("business_name", e.target.value)} placeholder="Laurel Fork Root Co." />
                </Field>
                <Field label="Dealer license number">
                  <Input className="mono" value={dealer.license_no} onChange={(e) => set("license_no", e.target.value)} />
                </Field>
                <Field label="License expires">
                  <Input type="date" value={dealer.license_expires ?? ""} onChange={(e) => set("license_expires", e.target.value || null)} />
                </Field>
                <Field label="Contact name">
                  <Input value={dealer.contact_name} onChange={(e) => set("contact_name", e.target.value)} />
                </Field>
                <Field label="Phone">
                  <Input value={dealer.phone ?? ""} onChange={(e) => set("phone", e.target.value || null)} />
                </Field>
                <Field label="Street or PO box" className="span2">
                  <Input value={dealer.street} onChange={(e) => set("street", e.target.value)} />
                </Field>
                <Field label="City">
                  <Input value={dealer.city} onChange={(e) => set("city", e.target.value)} />
                </Field>
                <div className="grid2">
                  <Field label="State">
                    <Select value={dealer.state || dealer.license_state} onChange={(e) => set("state", e.target.value)}>
                      {states.map((s) => (
                        <option key={s.state}>{s.state}</option>
                      ))}
                    </Select>
                  </Field>
                  <Field label="ZIP">
                    <Input value={dealer.zip} onChange={(e) => set("zip", e.target.value)} />
                  </Field>
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="stack loose">
              <div>
                <h2>Protect the ledger</h2>
                <p className="muted" style={{ marginTop: 6 }}>Purchase records hold diggers' ID numbers and addresses. Sangbook encrypts the whole ledger on this computer; you unlock it with a passphrase.</p>
              </div>
              <Field label="Passphrase" hint="A short sentence is easy to remember and hard to guess.">
                <Input type="password" autoFocus value={pass} onChange={(e) => setPass(e.target.value)} autoComplete="new-password" />
                <div className={`strength s${score}`} aria-label={`Strength ${score} of 4`}>
                  <span />
                  <span />
                  <span />
                  <span />
                </div>
              </Field>
              <Field label="Type it again" error={pass2 && pass !== pass2 ? "The passphrases do not match" : null}>
                <Input type="password" value={pass2} onChange={(e) => setPass2(e.target.value)} autoComplete="new-password" onKeyDown={(e) => e.key === "Enter" && canNext && void create()} />
              </Field>
              {error && <Banner tone="bad">{error}</Banner>}
            </div>
          )}

          {step === 3 && recovery && (
            <div className="stack loose">
              <div>
                <h2>Write down your recovery key</h2>
                <p className="muted" style={{ marginTop: 6 }}>If the passphrase is ever forgotten, this key is the only other way into your records. Keep it on paper, away from this computer.</p>
              </div>
              <div className="recovery" data-testid="recovery-key">
                {recovery}
              </div>
              <div className="row">
                <Button
                  size="sm"
                  icon={<Copy size={15} />}
                  onClick={() => {
                    void navigator.clipboard?.writeText(recovery);
                    toast("Recovery key copied", "Paste it somewhere safe, then clear your clipboard.");
                  }}
                >
                  Copy
                </Button>
                <Button size="sm" icon={<KeyRound size={15} />} onClick={() => window.print()}>
                  Print
                </Button>
              </div>
              <Check checked={saved} onChange={setSaved}>
                I have written the recovery key down and stored it safely.
              </Check>
              <Button variant="primary" size="lg" block disabled={!saved} icon={<ShieldCheck size={18} />} onClick={onDone}>
                Open my ledger
              </Button>
            </div>
          )}

          {step < 3 && (
            <div className="row between" style={{ marginTop: 28 }}>
              <Button variant="ghost" icon={<ArrowLeft size={16} />} disabled={step === 0} onClick={() => setStep((s) => s - 1)}>
                Back
              </Button>
              {step < 2 ? (
                <Button variant="primary" size="lg" disabled={!canNext} onClick={() => setStep((s) => s + 1)}>
                  Continue <ArrowRight size={17} />
                </Button>
              ) : (
                <Button variant="primary" size="lg" disabled={!canNext || busy} onClick={create}>
                  {busy ? "Encrypting…" : "Create encrypted ledger"}
                </Button>
              )}
            </div>
          )}
        </div>
      </div>
      {restoring && <RestoreModal onClose={() => setRestoring(false)} onDone={onDone} />}
    </div>
  );
}

export function RestoreModal({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [file, setFile] = useState<{ name: string; data_base64: string } | null>(null);
  const [secret, setSecret] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  async function restore() {
    setBusy(true);
    setError(null);
    try {
      await call("restore_backup", { data_base64: file?.data_base64, secret });
      onDone();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal
      title="Restore from a backup"
      subtitle="Bring a ledger to a new computer. The backup stays encrypted until you unlock it."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!file || !secret || busy} onClick={restore}>
            {busy ? "Restoring…" : "Restore and unlock"}
          </Button>
        </>
      }
    >
      <div className="stack">
        <Button icon={<Upload size={16} />} onClick={async () => setFile(await pickFile(".sangbook-backup,application/octet-stream"))}>
          {file ? file.name : "Choose backup file…"}
        </Button>
        <Field label="Passphrase or recovery key">
          <Input type="password" value={secret} onChange={(e) => setSecret(e.target.value)} />
        </Field>
        {error && <Banner tone="bad">{error}</Banner>}
      </div>
    </Modal>
  );
}
