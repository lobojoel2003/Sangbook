// Shapes returned by sangbook-core (serde, snake_case). Dates are ISO strings:
// `YYYY-MM-DD` for dates and `YYYY-MM-DDTHH:MM:SS` for local date-times.

export type Condition = "green" | "dry";
export type RootType = "wild" | "wild_simulated" | "woodsgrown" | "cultivated";
export type LandKind = "private" | "own" | "public";
export type IdType = "drivers_license" | "state_id" | "passport" | "military" | "tribal" | "other";
export type Severity = "info" | "warn" | "block";
export type BatchStatus = "open" | "sealed" | "certified" | "weight_receipt";
export type WeightUnit = "lb" | "oz" | "g" | "kg";
export type VerificationStatus = "verified" | "reviewed" | "draft";

export interface BuildInfo {
  version: string;
  build_number: string;
  commit: string;
  channel: string;
  build_date: string;
  full: string;
}

export interface AppInfo {
  build: BuildInfo;
  shell: string;
  data_dir: string;
  ledger_exists: boolean;
  unlocked: boolean;
  now: string;
  clock_pinned: boolean;
  states: number;
  os: string;
  arch: string;
}

export interface DealerProfile {
  business_name: string;
  contact_name: string;
  license_state: string;
  license_no: string;
  license_expires: string | null;
  street: string;
  city: string;
  state: string;
  zip: string;
  county: string | null;
  phone: string | null;
  email: string | null;
}

export interface Preferences {
  display_unit: WeightUnit;
  default_green_price_cents: number | null;
  default_dry_price_cents: number | null;
  auto_lock_minutes: number;
  receipt_footer: string | null;
  receipt_width: "thermal80" | "letter";
}

export interface Digger {
  id: number;
  first_name: string;
  middle_name: string | null;
  last_name: string;
  suffix: string | null;
  dob: string | null;
  street: string;
  city: string;
  state: string;
  zip: string;
  county: string | null;
  phone: string | null;
  id_type: IdType;
  id_number: string | null;
  id_state: string | null;
  id_expires: string | null;
  license_no: string | null;
  license_expires: string | null;
  notes: string | null;
  created_at?: string | null;
  updated_at?: string | null;
}

export interface DiggerRow extends Digger {
  season_purchases: number;
  season_weight_mg: number;
  season_paid_cents: number;
  last_purchase: string | null;
  active_permissions: number;
}

export interface Permission {
  id: number;
  digger_id: number;
  kind: LandKind;
  landowner_name: string | null;
  landowner_phone: string | null;
  property: string | null;
  county: string | null;
  state: string;
  valid_from: string | null;
  valid_to: string | null;
  written: boolean;
  permit_no: string | null;
  document_name: string | null;
  document_mime: string | null;
  has_document: boolean;
  revoked: boolean;
  notes: string | null;
  created_at?: string | null;
}

export interface Finding {
  code: string;
  severity: Severity;
  title: string;
  detail: string;
  overridable: boolean;
  rule: string | null;
}

export interface Override {
  code: string;
  reason: string;
}

export interface PurchaseDraft {
  digger_id: number;
  purchased_at?: string | null;
  harvest_state: string;
  harvest_county: string | null;
  harvest_year: number;
  harvest_month: number | null;
  land_kind: LandKind;
  permission_id: number | null;
  condition: Condition;
  root_type: RootType;
  weight_mg: number;
  weight_source: "scale" | "manual";
  scale_raw: string | null;
  scale_stable: boolean | null;
  price_per_lb_cents: number | null;
  attested: boolean;
  origin_certificate: string | null;
  notes: string | null;
}

export interface Purchase {
  id: number;
  serial: string;
  season: number;
  purchased_at: string;
  dealer_state: string;
  digger_id: number;
  digger: Digger;
  harvest_state: string;
  harvest_county: string | null;
  harvest_year: number;
  harvest_month: number | null;
  land_kind: LandKind;
  permission_id: number | null;
  permission_summary: string | null;
  condition: Condition;
  root_type: RootType;
  weight_mg: number;
  weight_source: "scale" | "manual";
  scale_raw: string | null;
  scale_stable: boolean | null;
  price_per_lb_cents: number | null;
  total_cents: number;
  attested: boolean;
  origin_certificate: string | null;
  findings: Finding[];
  overrides: Override[];
  batch_id: number | null;
  batch_number: string | null;
  rules_version: string;
  verification_code: string;
  notes: string | null;
  voided: boolean;
  void_reason: string | null;
  voided_at: string | null;
  created_at: string;
}

export interface SeasonTotals {
  purchases: number;
  green_mg: number;
  dry_mg: number;
  paid_cents: number;
}

export interface CheckResult {
  findings: Finding[];
  unresolved: number;
  total_cents: number;
  season: number;
  season_label: string;
  purchased_at: string;
  serial_preview: string | null;
  digger_totals: SeasonTotals | null;
  draft: PurchaseDraft;
}

export interface BatchStats {
  purchases: number;
  diggers: number;
  green_mg: number;
  dry_mg: number;
  paid_cents: number;
  expected_dry_mg: number;
  observed_ratio: number | null;
  variance_mg: number | null;
  sold_mg: number;
  counties: string[];
  first_purchase: string | null;
  last_purchase: string | null;
}

export interface Batch {
  id: number;
  number: string;
  state: string;
  season: number;
  status: BatchStatus;
  certify_as: Condition;
  label: string | null;
  dried_weight_mg: number | null;
  dried_on: string | null;
  certificate_no: string | null;
  certified_on: string | null;
  certified_weight_mg: number | null;
  inspector: string | null;
  weight_receipt_no: string | null;
  weight_receipt_on: string | null;
  notes: string | null;
  created_at: string;
  sealed_at: string | null;
  stats: BatchStats;
}

export interface BatchDetail {
  batch: Batch;
  purchases: Purchase[];
  eligible: Purchase[];
  drying_ratio: number;
  certified_by: string | null;
  submission: string | null;
}

export interface Sale {
  id: number;
  sold_on: string;
  season: number;
  buyer_name: string;
  buyer_license: string | null;
  buyer_state: string | null;
  batch_id: number | null;
  batch_number: string | null;
  certificate_no: string | null;
  condition: Condition;
  weight_mg: number;
  total_cents: number | null;
  export: boolean;
  notes: string | null;
  created_at: string;
}

export interface ReceiptLine {
  label: string;
  value: string;
}

export interface Receipt {
  purchase_id: number;
  serial: string;
  voided: boolean;
  dealer_name: string;
  dealer_address: string;
  dealer_license: string;
  dealer_phone: string | null;
  state_name: string;
  digger_name: string;
  digger_id_masked: string | null;
  digger_phone: string | null;
  date: string;
  lines: ReceiptLine[];
  weight: string;
  price_per_lb: string | null;
  total: string;
  season_label: string;
  season_lines: ReceiptLine[];
  verification_code: string;
  qr_payload: string;
  qr_svg: string;
  footer: string;
  sms_text: string;
}

export interface WindowStatus {
  open: boolean;
  label: string;
  closes_on: string | null;
  opens_on: string | null;
}

export interface Deadline {
  label: string;
  date: string;
  days: number;
}

export interface Agency {
  name: string;
  program: string | null;
  url: string | null;
  phone: string | null;
  email: string | null;
}

export interface SeasonInfo {
  today: string;
  season: number;
  season_label: string;
  state: string;
  state_name: string;
  rules_version: string;
  verification: VerificationStatus;
  agency: Agency;
  harvest: WindowStatus;
  green: WindowStatus;
  dry: WindowStatus;
  deadlines: Deadline[];
  counties: string[];
  required_fields: string[];
  plant: { min_age_years: number; min_prongs: number; plant_seeds: boolean; attestation_required: boolean; notes: string | null };
  digger: { license_required: boolean; license_label: string | null; min_age: number | null; photo_id_required: boolean; notes: string | null };
  land: { landowner_permission_required: boolean; written_permission_required: boolean; permission_max_days: number | null; state_land: string; national_forest: string; notes: string | null };
  drying_ratio: number;
  serial_source: "dealer" | "state_issued";
  portal: { name: string; url: string } | null;
}

export interface CountyRow {
  harvest_state: string;
  county: string;
  purchases: number;
  diggers: number;
  green_mg: number;
  dry_mg: number;
  paid_cents: number;
}

export interface Totals {
  purchases: number;
  diggers: number;
  green_mg: number;
  dry_mg: number;
  paid_cents: number;
  voided: number;
  out_of_state_mg: number;
}

export interface Inventory {
  certified_mg: number;
  weight_receipt_mg: number;
  sold_mg: number;
  exported_mg: number;
  uncertified_green_mg: number;
  uncertified_dry_mg: number;
}

export interface Dashboard {
  today: { purchases: number; green_mg: number; dry_mg: number; paid_cents: number };
  season: Totals;
  season_label: string;
  inventory: Inventory;
  counties: CountyRow[];
  weeks: { week: string; green_mg: number; dry_mg: number }[];
  recent: Purchase[];
  open_batches: number;
  unbatched: number;
  unbatched_green_mg: number;
  unbatched_dry_mg: number;
  outbox_pending: number;
  serials_left: number | null;
  info: SeasonInfo;
}

export interface AnnualReport {
  state: string;
  state_name: string;
  agency: string;
  season: number;
  season_label: string;
  from: string;
  to: string;
  due: string | null;
  report_name: string;
  dealer: DealerProfile;
  rules_version: string;
  counties: CountyRow[];
  months: { month: string; purchases: number; green_mg: number; dry_mg: number; paid_cents: number }[];
  totals: Totals;
  batches: Batch[];
  sales: Sale[];
  inventory: Inventory;
  generated_at: string;
}

export interface IdCard {
  issuer_iin: string | null;
  issuer_state: string | null;
  aamva_version: number | null;
  document_type: string | null;
  id_number: string | null;
  first_name: string | null;
  middle_name: string | null;
  last_name: string | null;
  suffix: string | null;
  dob: string | null;
  issued: string | null;
  expires: string | null;
  sex: string | null;
  street: string | null;
  city: string | null;
  state: string | null;
  zip: string | null;
  country: string | null;
}

export interface Reading {
  weight_mg: number;
  unit: WeightUnit;
  display: string;
  stability: "stable" | "motion" | "overload" | "unknown";
  raw: string;
  at_ms: number;
}

export interface ScaleStatus {
  mode: "manual" | "serial" | "simulated";
  connected: boolean;
  port: string | null;
  reading: Reading | null;
  age_ms: number | null;
  error: string | null;
}

export interface ScaleConfig {
  mode: "manual" | "serial" | "simulated";
  port: string | null;
  baud: number;
  poll_command: string | null;
  poll_interval_ms: number;
  make_model: string | null;
  serial_number: string | null;
  legal_for_trade: boolean;
  ntep_cc: string | null;
  inspected_on: string | null;
  inspection_expires: string | null;
}

export interface PortInfo {
  name: string;
  kind: string;
  description: string | null;
}

export interface RulesSummary {
  state: string;
  name: string;
  version: string;
  embedded_version: string | null;
  origin: "embedded" | "installed";
  verification: VerificationStatus;
  last_reviewed: string;
  agency: string;
  harvest: string;
  green_purchase: string[];
  dry_purchase: string[];
  retention_years: number;
}

export interface OutboxItem {
  id: number;
  created_at: string;
  channel: string;
  recipient: string;
  body: string;
  purchase_id: number | null;
  status: "queued" | "sent" | "failed" | "cancelled";
  attempts: number;
  last_error: string | null;
  sent_at: string | null;
}

export interface SerialBook {
  id: number;
  state: string;
  first: number;
  last: number;
  next: number;
  remaining: number;
  issued_on: string | null;
  note: string | null;
  added_at: string;
}

export interface AuditEntry {
  id: number;
  at: string;
  action: string;
  entity: string;
  entity_id: number | null;
  details: Record<string, unknown>;
  hash: string;
}

export interface FileResult {
  file_name: string;
  mime: string;
  bytes: number;
  path?: string;
  data_base64?: string;
}
