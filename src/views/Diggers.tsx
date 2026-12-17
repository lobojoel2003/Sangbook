import { Edit3, FileDown, FileText, Paperclip, Plus, Search, UserPlus, Users } from "lucide-react";
import { useState } from "react";
import { call } from "../api";
import { DiggerForm } from "../components/DiggerForm";
import { Page } from "../components/Page";
import { PermissionForm } from "../components/PermissionForm";
import { Button, Drawer, Empty, Input, Pill, Stat, Tabs, useToast } from "../components/ui";
import { useApp } from "../context";
import { address, date, fullName, initials, landLabel, lb, money, seasonLabel, shortDate } from "../format";
import { useCall, useDebounced } from "../hooks";
import { exportFile } from "../platform";
import type { Digger, DiggerRow, Permission, Purchase, SeasonTotals } from "../types";

export default function Diggers() {
  const { season, nav, tick } = useApp();
  const [q, setQ] = useState("");
  const dq = useDebounced(q, 200);
  const [open, setOpen] = useState<number | null>((nav.params.digger as number) ?? null);
  const [creating, setCreating] = useState(false);
  const { data, reload } = useCall<DiggerRow[]>("diggers_list", { search: dq || null }, [dq, tick]);
  const rows = data ?? [];
  if (!season) return null;
  const active = rows.filter((r) => r.season_purchases > 0).length;

  return (
    <Page
      title="Diggers"
      subtitle={`${rows.length} on file · ${active} sold this season`}
      actions={
        <Button variant="primary" icon={<UserPlus size={16} />} onClick={() => setCreating(true)}>
          New digger
        </Button>
      }
    >
      <div className="toolbar">
        <div className="search">
          <Search size={16} />
          <Input placeholder="Search name, ID, phone or county" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search diggers" />
        </div>
      </div>
      <div className="card">
        {rows.length === 0 ? (
          <Empty icon={<Users size={22} />} title="No diggers yet">Scan an ID at the buying table, or add a digger by hand.</Empty>
        ) : (
          <div className="tbl-wrap" style={{ maxHeight: "calc(100vh - 230px)" }}>
            <table className="tbl">
              <thead>
                <tr>
                  <th>Digger</th>
                  <th>Photo ID</th>
                  <th>Phone</th>
                  <th>Permissions</th>
                  <th className="num">Sales ({seasonLabel(season.season)})</th>
                  <th className="num">Weight</th>
                  <th className="num">Paid</th>
                  <th>Last sale</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const expired = r.id_expires && r.id_expires < season.today;
                  return (
                    <tr key={r.id} className="clickable" onClick={() => setOpen(r.id)}>
                      <td>
                        <div className="row">
                          <span className="avatar">{initials(r)}</span>
                          <div>
                            <div style={{ fontWeight: 600 }}>{fullName(r)}</div>
                            <div className="small muted">{[r.city, r.county && `${r.county} Co.`].filter(Boolean).join(" · ")}</div>
                          </div>
                        </div>
                      </td>
                      <td>{r.id_number ? <Pill tone={expired ? "bad" : "outline"}>{r.id_state} ••{r.id_number.slice(-4)}{expired ? " · expired" : ""}</Pill> : <Pill tone="bad">None</Pill>}</td>
                      <td className="small">{r.phone ?? "—"}</td>
                      <td>{r.active_permissions > 0 ? <Pill tone="ok">{r.active_permissions} on file</Pill> : <Pill tone="warn">None</Pill>}</td>
                      <td className="num">{r.season_purchases}</td>
                      <td className="num">{lb(r.season_weight_mg, 2)}</td>
                      <td className="num">{money(r.season_paid_cents)}</td>
                      <td className="small muted">{shortDate(r.last_purchase)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
      {open && <DiggerDrawer id={open} onClose={() => setOpen(null)} onChanged={reload} />}
      {creating && (
        <DiggerForm
          defaultState={season.state}
          licenseLabel={season.digger.license_required ? season.digger.license_label : null}
          onClose={() => setCreating(false)}
          onSaved={(d) => {
            setCreating(false);
            void reload();
            setOpen(d.id);
          }}
        />
      )}
    </Page>
  );
}

interface Detail {
  digger: Digger;
  permissions: Permission[];
  totals: SeasonTotals;
  season: number;
  purchases: Purchase[];
}

function DiggerDrawer({ id, onClose, onChanged }: { id: number; onClose: () => void; onChanged: () => void }) {
  const { season, navigate } = useApp();
  const toast = useToast();
  const [tab, setTab] = useState<"profile" | "land" | "sales">("profile");
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  const { data, reload } = useCall<Detail>("digger_get", { id }, [id]);
  if (!data || !season) return null;
  const d = data.digger;
  const expired = d.id_expires && d.id_expires < season.today;

  return (
    <Drawer
      head={<span className="avatar lg">{initials(d)}</span>}
      title={fullName(d)}
      subtitle={address(d) || "No address on file"}
      onClose={onClose}
      footer={
        <>
          <Button icon={<FileDown size={15} />} onClick={() => void exportFile("digger_record_pdf", { digger_id: d.id }, `season-record-${d.last_name.toLowerCase()}-${data.season}.pdf`, true)}>
            Season record
          </Button>
          <div className="grow" />
          <Button variant="primary" onClick={() => navigate("buy")}>
            Buy from {d.first_name}
          </Button>
        </>
      }
    >
      <div className="grid3">
        <Stat k="Sales" v={data.totals.purchases} />
        <Stat k="Weight" v={lb(data.totals.green_mg + data.totals.dry_mg, 2)} s={`${lb(data.totals.green_mg, 2)} green`} />
        <Stat k="Paid" v={money(data.totals.paid_cents)} s={`season ${seasonLabel(data.season)}`} />
      </div>
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          { value: "profile", label: "Profile" },
          { value: "land", label: `Land & permission (${data.permissions.filter((p) => !p.revoked).length})` },
          { value: "sales", label: `Sales (${data.purchases.length})` },
        ]}
      />
      {tab === "profile" && (
        <div className="stack">
          <dl className="kv">
            <dt>Photo ID</dt>
            <dd>
              {d.id_number ? (
                <>
                  <span className="mono">{d.id_number}</span> · {d.id_state} {d.id_expires && <Pill tone={expired ? "bad" : "ok"}>{expired ? "Expired" : "Expires"} {date(d.id_expires)}</Pill>}
                </>
              ) : (
                <Pill tone="bad">Not recorded</Pill>
              )}
            </dd>
            <dt>Date of birth</dt>
            <dd>{date(d.dob)}</dd>
            <dt>Harvest license</dt>
            <dd>{d.license_no ? `${d.license_no}${d.license_expires ? ` · to ${date(d.license_expires)}` : ""}` : "—"}</dd>
            <dt>Phone</dt>
            <dd>{d.phone ?? "—"}</dd>
            <dt>County</dt>
            <dd>{d.county ?? "—"}</dd>
            <dt>Notes</dt>
            <dd>{d.notes ?? "—"}</dd>
            <dt>On file since</dt>
            <dd>{date(d.created_at)}</dd>
          </dl>
          <Button icon={<Edit3 size={15} />} onClick={() => setEditing(true)} style={{ alignSelf: "flex-start" }}>
            Edit profile
          </Button>
        </div>
      )}
      {tab === "land" && (
        <div className="stack">
          {data.permissions.length === 0 && <p className="muted">No permissions on file. {season.land.landowner_permission_required ? `${season.state_name} requires the landowner's permission.` : ""}</p>}
          {data.permissions.map((p) => (
            <div key={p.id} className="card pad stack tight" style={{ opacity: p.revoked ? 0.6 : 1 }}>
              <div className="row between">
                <strong>{p.kind === "private" ? p.landowner_name : p.kind === "public" ? `Permit ${p.permit_no}` : "Own land"}</strong>
                {p.revoked ? <Pill tone="bad">Revoked</Pill> : p.valid_to && p.valid_to < season.today ? <Pill tone="warn">Expired</Pill> : <Pill tone="ok">Active</Pill>}
              </div>
              <div className="small ink2">
                {landLabel[p.kind]} · {[p.property, p.county && `${p.county} County`, p.state].filter(Boolean).join(", ")}
              </div>
              <div className="small muted">
                {p.valid_from || p.valid_to ? `${date(p.valid_from)} – ${date(p.valid_to)}` : "No dates"} {p.written ? "· written" : ""} {p.landowner_phone ? `· ${p.landowner_phone}` : ""}
              </div>
              <div className="row" style={{ marginTop: 4 }}>
                {p.has_document && (
                  <Button size="sm" icon={<Paperclip size={14} />} onClick={() => void exportFile("permission_document", { id: p.id }, p.document_name ?? "permission", true)}>
                    {p.document_name ?? "Scan"}
                  </Button>
                )}
                <Button size="sm" icon={<FileText size={14} />} onClick={() => void exportFile("permission_form_pdf", { digger_id: d.id, permission_id: p.id }, "landowner-permission.pdf", true)}>
                  Print form
                </Button>
                {!p.revoked && (
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={async () => {
                      await call("permission_revoke", { id: p.id, reason: "Revoked by dealer" });
                      toast("Permission revoked");
                      void reload();
                    }}
                  >
                    Revoke
                  </Button>
                )}
              </div>
            </div>
          ))}
          <Button icon={<Plus size={15} />} onClick={() => setAdding(true)} style={{ alignSelf: "flex-start" }}>
            Add permission
          </Button>
        </div>
      )}
      {tab === "sales" && (
        <div className="card">
          <table className="tbl">
            <thead>
              <tr>
                <th>Record</th>
                <th>Date</th>
                <th>Roots</th>
                <th className="num">Weight</th>
                <th className="num">Paid</th>
              </tr>
            </thead>
            <tbody>
              {data.purchases.map((p) => (
                <tr key={p.id} className={p.voided ? "void" : undefined}>
                  <td className="mono">{p.serial}</td>
                  <td>{shortDate(p.purchased_at)}</td>
                  <td>
                    <Pill tone={p.condition === "green" ? "green" : "dry"}>{p.condition === "green" ? "Green" : "Dry"}</Pill>
                  </td>
                  <td className="num">{lb(p.weight_mg)}</td>
                  <td className="num">{money(p.total_cents)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {editing && (
        <DiggerForm
          initial={d}
          defaultState={season.state}
          licenseLabel={season.digger.license_required ? season.digger.license_label : null}
          onClose={() => setEditing(false)}
          onSaved={() => {
            setEditing(false);
            void reload();
            onChanged();
          }}
        />
      )}
      {adding && (
        <PermissionForm
          diggerId={d.id}
          state={season.state}
          counties={season.counties}
          season={season.season}
          writtenRequired={season.land.written_permission_required}
          maxDays={season.land.permission_max_days}
          onClose={() => setAdding(false)}
          onSaved={() => {
            setAdding(false);
            void reload();
            onChanged();
          }}
        />
      )}
    </Drawer>
  );
}
