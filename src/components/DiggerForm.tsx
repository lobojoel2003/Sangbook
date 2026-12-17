import { useState } from "react";
import { call } from "../api";
import type { Digger, IdType } from "../types";
import { Banner, Button, Field, Input, Modal, Select, Textarea } from "./ui";

export const BLANK_DIGGER: Digger = {
  id: 0,
  first_name: "",
  middle_name: null,
  last_name: "",
  suffix: null,
  dob: null,
  street: "",
  city: "",
  state: "",
  zip: "",
  county: null,
  phone: null,
  id_type: "drivers_license",
  id_number: null,
  id_state: null,
  id_expires: null,
  license_no: null,
  license_expires: null,
  notes: null,
};

const ID_TYPES: [IdType, string][] = [
  ["drivers_license", "Driver's license"],
  ["state_id", "State ID card"],
  ["passport", "Passport"],
  ["military", "Military ID"],
  ["tribal", "Tribal ID"],
  ["other", "Other photo ID"],
];

export function DiggerForm({ initial, licenseLabel, defaultState, onClose, onSaved }: { initial?: Digger; licenseLabel?: string | null; defaultState: string; onClose: () => void; onSaved: (d: Digger) => void }) {
  const [d, setD] = useState<Digger>(initial ?? { ...BLANK_DIGGER, state: defaultState, id_state: defaultState });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const set = <K extends keyof Digger>(k: K, v: Digger[K]) => setD((x) => ({ ...x, [k]: v }));
  const opt = (v: string) => (v.trim() ? v : null);

  async function save() {
    setBusy(true);
    setError(null);
    try {
      onSaved(await call<Digger>("digger_save", { digger: d }));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      wide
      title={d.id ? "Edit digger" : "New digger"}
      subtitle="Scanning the back of the ID fills most of this in. Check it against the card."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={busy || !d.first_name.trim() || !d.last_name.trim()} onClick={save}>
            {busy ? "Saving…" : "Save digger"}
          </Button>
        </>
      }
    >
      <div className="stack">
        <div className="grid4">
          <Field label="First name" className="span2">
            <Input autoFocus value={d.first_name} onChange={(e) => set("first_name", e.target.value)} />
          </Field>
          <Field label="Middle">
            <Input value={d.middle_name ?? ""} onChange={(e) => set("middle_name", opt(e.target.value))} />
          </Field>
          <Field label="Suffix">
            <Input value={d.suffix ?? ""} onChange={(e) => set("suffix", opt(e.target.value))} />
          </Field>
          <Field label="Last name" className="span2">
            <Input value={d.last_name} onChange={(e) => set("last_name", e.target.value)} />
          </Field>
          <Field label="Date of birth">
            <Input type="date" value={d.dob ?? ""} onChange={(e) => set("dob", opt(e.target.value))} />
          </Field>
          <Field label="Phone (for texted receipts)">
            <Input value={d.phone ?? ""} onChange={(e) => set("phone", opt(e.target.value))} />
          </Field>
          <Field label="Street" className="span2">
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
        </div>
        <div className="section-title" style={{ marginTop: 6 }}>
          Government photo ID
        </div>
        <div className="grid4">
          <Field label="Type">
            <Select value={d.id_type} onChange={(e) => set("id_type", e.target.value as IdType)}>
              {ID_TYPES.map(([v, l]) => (
                <option key={v} value={v}>
                  {l}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="ID number">
            <Input className="mono" value={d.id_number ?? ""} onChange={(e) => set("id_number", opt(e.target.value))} />
          </Field>
          <Field label="Issued by (state)">
            <Input value={d.id_state ?? ""} maxLength={2} onChange={(e) => set("id_state", opt(e.target.value.toUpperCase()))} />
          </Field>
          <Field label="Expires">
            <Input type="date" value={d.id_expires ?? ""} onChange={(e) => set("id_expires", opt(e.target.value))} />
          </Field>
          <Field label={licenseLabel ? `${licenseLabel[0].toUpperCase()}${licenseLabel.slice(1)} no.` : "Harvest license / permit no."} hint={licenseLabel ? "Required in your state" : "If the state issues one"} className="span2">
            <Input className="mono" value={d.license_no ?? ""} onChange={(e) => set("license_no", opt(e.target.value))} />
          </Field>
          <Field label="License expires">
            <Input type="date" value={d.license_expires ?? ""} onChange={(e) => set("license_expires", opt(e.target.value))} />
          </Field>
          <Field label="County of residence">
            <Input value={d.county ?? ""} onChange={(e) => set("county", opt(e.target.value))} />
          </Field>
        </div>
        <Field label="Notes">
          <Textarea value={d.notes ?? ""} onChange={(e) => set("notes", opt(e.target.value))} placeholder="Anything worth remembering about this digger" />
        </Field>
        {error && <Banner tone="bad">{error}</Banner>}
      </div>
    </Modal>
  );
}
