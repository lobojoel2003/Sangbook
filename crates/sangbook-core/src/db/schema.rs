//! Schema migrations, applied in order and tracked with `PRAGMA user_version`.

pub const MIGRATIONS: &[&str] = &[
    // 1 — initial ledger
    r#"
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE diggers (
    id              INTEGER PRIMARY KEY,
    first_name      TEXT NOT NULL,
    middle_name     TEXT,
    last_name       TEXT NOT NULL,
    suffix          TEXT,
    dob             TEXT,
    street          TEXT NOT NULL DEFAULT '',
    city            TEXT NOT NULL DEFAULT '',
    state           TEXT NOT NULL DEFAULT '',
    zip             TEXT NOT NULL DEFAULT '',
    county          TEXT,
    phone           TEXT,
    id_type         TEXT NOT NULL DEFAULT 'drivers_license',
    id_number       TEXT,
    id_state        TEXT,
    id_expires      TEXT,
    license_no      TEXT,
    license_expires TEXT,
    notes           TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE UNIQUE INDEX diggers_id_document ON diggers (IFNULL(id_state, ''), id_number) WHERE id_number IS NOT NULL;
CREATE INDEX diggers_name ON diggers (last_name COLLATE NOCASE, first_name COLLATE NOCASE);

CREATE TABLE permissions (
    id              INTEGER PRIMARY KEY,
    digger_id       INTEGER NOT NULL REFERENCES diggers (id),
    kind            TEXT NOT NULL,
    landowner_name  TEXT,
    landowner_phone TEXT,
    property        TEXT,
    county          TEXT,
    state           TEXT NOT NULL,
    valid_from      TEXT,
    valid_to        TEXT,
    written         INTEGER NOT NULL DEFAULT 0,
    permit_no       TEXT,
    document_name   TEXT,
    document_mime   TEXT,
    document        BLOB,
    revoked         INTEGER NOT NULL DEFAULT 0,
    notes           TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX permissions_digger ON permissions (digger_id);

CREATE TABLE batches (
    id                  INTEGER PRIMARY KEY,
    number              TEXT NOT NULL UNIQUE,
    state               TEXT NOT NULL,
    season              INTEGER NOT NULL,
    status              TEXT NOT NULL,
    certify_as          TEXT NOT NULL,
    label               TEXT,
    dried_weight_mg     INTEGER,
    dried_on            TEXT,
    certificate_no      TEXT,
    certified_on        TEXT,
    certified_weight_mg INTEGER,
    inspector           TEXT,
    weight_receipt_no   TEXT,
    weight_receipt_on   TEXT,
    notes               TEXT,
    created_at          TEXT NOT NULL,
    sealed_at           TEXT
);

CREATE TABLE purchases (
    id                 INTEGER PRIMARY KEY,
    serial             TEXT NOT NULL UNIQUE,
    season             INTEGER NOT NULL,
    purchased_at       TEXT NOT NULL,
    dealer_state       TEXT NOT NULL,
    digger_id          INTEGER NOT NULL REFERENCES diggers (id),
    digger_json        TEXT NOT NULL,
    harvest_state      TEXT NOT NULL,
    harvest_county     TEXT,
    harvest_year       INTEGER NOT NULL,
    harvest_month      INTEGER,
    land_kind          TEXT NOT NULL,
    permission_id      INTEGER REFERENCES permissions (id),
    permission_summary TEXT,
    condition          TEXT NOT NULL CHECK (condition IN ('green', 'dry')),
    root_type          TEXT NOT NULL,
    weight_mg          INTEGER NOT NULL CHECK (weight_mg > 0),
    weight_source      TEXT NOT NULL,
    scale_raw          TEXT,
    scale_stable       INTEGER,
    price_per_lb_cents INTEGER,
    total_cents        INTEGER NOT NULL,
    attested           INTEGER NOT NULL,
    origin_certificate TEXT,
    findings_json      TEXT NOT NULL,
    overrides_json     TEXT NOT NULL,
    batch_id           INTEGER REFERENCES batches (id),
    rules_version      TEXT NOT NULL,
    verification_code  TEXT NOT NULL,
    notes              TEXT,
    voided             INTEGER NOT NULL DEFAULT 0,
    void_reason        TEXT,
    voided_at          TEXT,
    created_at         TEXT NOT NULL
);
CREATE INDEX purchases_season ON purchases (season, purchased_at);
CREATE INDEX purchases_digger ON purchases (digger_id);
CREATE INDEX purchases_batch ON purchases (batch_id);

CREATE TABLE serials (
    state  TEXT NOT NULL,
    season INTEGER NOT NULL,
    kind   TEXT NOT NULL,
    next   INTEGER NOT NULL,
    PRIMARY KEY (state, season, kind)
);

-- Blocks of form numbers issued by the state (e.g. 25 serial-numbered forms).
CREATE TABLE serial_books (
    id        INTEGER PRIMARY KEY,
    state     TEXT NOT NULL,
    first     INTEGER NOT NULL,
    last      INTEGER NOT NULL CHECK (last >= first),
    next      INTEGER NOT NULL,
    issued_on TEXT,
    note      TEXT,
    added_at  TEXT NOT NULL
);

CREATE TABLE sales (
    id             INTEGER PRIMARY KEY,
    sold_on        TEXT NOT NULL,
    season         INTEGER NOT NULL,
    buyer_name     TEXT NOT NULL,
    buyer_license  TEXT,
    buyer_state    TEXT,
    batch_id       INTEGER REFERENCES batches (id),
    certificate_no TEXT,
    condition      TEXT NOT NULL,
    weight_mg      INTEGER NOT NULL CHECK (weight_mg > 0),
    total_cents    INTEGER,
    export         INTEGER NOT NULL DEFAULT 0,
    notes          TEXT,
    created_at     TEXT NOT NULL
);

CREATE TABLE outbox (
    id          INTEGER PRIMARY KEY,
    created_at  TEXT NOT NULL,
    channel     TEXT NOT NULL,
    recipient   TEXT NOT NULL,
    body        TEXT NOT NULL,
    purchase_id INTEGER REFERENCES purchases (id),
    status      TEXT NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_error  TEXT,
    sent_at     TEXT
);

CREATE TABLE audit (
    id        INTEGER PRIMARY KEY,
    at        TEXT NOT NULL,
    action    TEXT NOT NULL,
    entity    TEXT NOT NULL,
    entity_id INTEGER,
    details   TEXT NOT NULL,
    prev_hash TEXT NOT NULL,
    hash      TEXT NOT NULL
);

-- Purchase records are kept for the state's retention period: void, never delete.
CREATE TRIGGER purchases_no_delete BEFORE DELETE ON purchases
BEGIN SELECT RAISE(ABORT, 'purchase records cannot be deleted; void them instead'); END;

CREATE TRIGGER purchases_immutable BEFORE UPDATE OF
    serial, season, purchased_at, dealer_state, digger_id, digger_json, harvest_state, harvest_county,
    harvest_year, harvest_month, condition, root_type, weight_mg, price_per_lb_cents, total_cents,
    verification_code, findings_json, overrides_json
ON purchases
BEGIN SELECT RAISE(ABORT, 'recorded purchase details cannot be changed; void and re-enter'); END;

CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit
BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;

CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit
BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;
"#,
];
