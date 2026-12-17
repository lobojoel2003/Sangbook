import { Paperclip, Printer } from "lucide-react";
import { useState } from "react";
import { call } from "../api";
import { exportFile, pickFile } from "../platform";
import type { LandKind, Permission } from "../types";
import { Banner, Button, Check, Field, Input, Modal, Seg, Select, Textarea } from "./ui";

export function PermissionForm({ diggerId, state, counties, season, writtenRequired, maxDays, onClose, onSaved }: { diggerId: number; state: string; counties: string[]; season: number; writtenRequired: boolean; maxDays: number | null; onClose: () => void; onSaved: (p: Permission) => void }) {
  const [p, setP] = useState({
    kind: "private" as LandKind,
    landowner_name: "",
    landowner_phone: "",
    property: "",
    county: "",
    state,
    valid_from: `${season}-09-01`,
    valid_to: maxDays ? "" : `${season}-12-31`,
    written: true,
    permit_no: "",
    notes: "",
  });
  const [doc, setDoc] = useState<{ name: string; mime: string; data_base64: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const set = <K extends keyof typeof p>(k: K, v: (typeof p)[K]) => setP((x) => ({ ...x, [k]: v }));

  async function save() {
    setBusy(true);
    setError(null);
    try {
      const nz = (v: string) => (v.trim() ? v.trim() : null);
      const saved = await call<Permission>("permission_add", {
        permission: { ...p, digger_id: diggerId, landowner_name: nz(p.landowner_name), landowner_phone: nz(p.landowner_phone), property: nz(p.property), county: nz(p.county), permit_no: nz(p.permit_no), notes: nz(p.notes), valid_from: nz(p.valid_from), valid_to: nz(p.valid_to) },
        document: doc,
      });
      onSaved(saved);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title="Where may this digger dig?"
      subtitle="Record the landowner's permission, the digger's own land, or a public land permit."
      onClose={onClose}
      footer={
        <>
          <Button icon={<Printer size={15} />} variant="ghost" onClick={() => void exportFile("permission_form_pdf", { digger_id: diggerId }, "landowner-permission.pdf", true)}>
            Print a blank permission form
          </Button>
          <div className="grow" />
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={busy} onClick={save}>
            Save
          </Button>
        </>
      }
    >
      <div className="stack">
        <Seg
          value={p.kind}
          onChange={(v) => set("kind", v)}
          options={[
            { value: "private", label: "Landowner permission" },
            { value: "own", label: "Own land" },
            { value: "public", label: "Public land permit" },
          ]}
        />
        {p.kind === "private" && (
          <div className="grid2">
            <Field label="Landowner or agent">
              <Input autoFocus value={p.landowner_name} onChange={(e) => set("landowner_name", e.target.value)} />
            </Field>
            <Field label="Landowner phone">
              <Input value={p.landowner_phone} onChange={(e) => set("landowner_phone", e.target.value)} />
            </Field>
          </div>
        )}
        {p.kind === "public" && (
          <Field label="Permit number" hint="For example a national forest ginseng permit">
            <Input className="mono" autoFocus value={p.permit_no} onChange={(e) => set("permit_no", e.target.value)} />
          </Field>
        )}
        <Field label="Property (road, parcel or description)">
          <Input value={p.property} onChange={(e) => set("property", e.target.value)} />
        </Field>
        <div className="grid3">
          <Field label="County">
            {counties.length ? (
              <Select value={p.county} onChange={(e) => set("county", e.target.value)}>
                <option value="">—</option>
                {counties.map((c) => (
                  <option key={c}>{c}</option>
                ))}
              </Select>
            ) : (
              <Input value={p.county} onChange={(e) => set("county", e.target.value)} />
            )}
          </Field>
          <Field label="Valid from">
            <Input type="date" value={p.valid_from} onChange={(e) => set("valid_from", e.target.value)} />
          </Field>
          <Field label="Valid until" hint={maxDays ? `At most ${maxDays} days in this state` : undefined}>
            <Input type="date" value={p.valid_to} onChange={(e) => set("valid_to", e.target.value)} />
          </Field>
        </div>
        {p.kind === "private" && (
          <Check checked={p.written} onChange={(v) => set("written", v)}>
            I have seen the landowner's signed, written permission{writtenRequired ? " (required in this state)" : ""}.
          </Check>
        )}
        <div className="row">
          <Button size="sm" icon={<Paperclip size={15} />} onClick={async () => setDoc(await pickFile("application/pdf,image/*"))}>
            {doc ? doc.name : "Attach a scan or photo"}
          </Button>
          <span className="small muted">Stored encrypted with the ledger.</span>
        </div>
        <Field label="Notes">
          <Textarea value={p.notes} onChange={(e) => set("notes", e.target.value)} />
        </Field>
        {error && <Banner tone="bad">{error}</Banner>}
      </div>
    </Modal>
  );
}
