//! A tamper-evident, append-only audit log.
//!
//! Each entry stores the SHA-256 of the previous entry's hash and its own
//! content, so editing or removing any record breaks the chain from that
//! point on. Triggers in the schema also refuse UPDATE and DELETE.

use crate::error::Result;
use chrono::NaiveDateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize)]
pub struct AuditEntry {
    pub id: i64,
    pub at: NaiveDateTime,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<i64>,
    pub details: serde_json::Value,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChainReport {
    pub entries: i64,
    pub intact: bool,
    pub first_broken_id: Option<i64>,
    pub head: String,
}

fn digest(prev: &str, at: &str, action: &str, entity: &str, entity_id: Option<i64>, details: &str) -> String {
    let mut h = Sha256::new();
    for part in [prev, at, action, entity, &entity_id.map(|i| i.to_string()).unwrap_or_default(), details] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    hex::encode(h.finalize())
}

pub fn append(conn: &Connection, action: &str, entity: &str, entity_id: Option<i64>, details: serde_json::Value) -> Result<String> {
    let prev: String = conn
        .query_row("SELECT hash FROM audit ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| GENESIS.to_string());
    let at = crate::db::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string();
    let details = serde_json::to_string(&details)?;
    let hash = digest(&prev, &at, action, entity, entity_id, &details);
    conn.execute(
        "INSERT INTO audit (at, action, entity, entity_id, details, prev_hash, hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![at, action, entity, entity_id, details, prev, hash],
    )?;
    Ok(hash)
}

pub fn verify(conn: &Connection) -> Result<ChainReport> {
    let mut stmt = conn.prepare("SELECT id, at, action, entity, entity_id, details, prev_hash, hash FROM audit ORDER BY id")?;
    let mut rows = stmt.query([])?;
    let mut prev = GENESIS.to_string();
    let mut entries = 0;
    let mut broken = None;
    while let Some(r) = rows.next()? {
        entries += 1;
        let id: i64 = r.get(0)?;
        let at: String = r.get(1)?;
        let action: String = r.get(2)?;
        let entity: String = r.get(3)?;
        let entity_id: Option<i64> = r.get(4)?;
        let details: String = r.get(5)?;
        let prev_hash: String = r.get(6)?;
        let hash: String = r.get(7)?;
        if broken.is_none() && (prev_hash != prev || digest(&prev, &at, &action, &entity, entity_id, &details) != hash) {
            broken = Some(id);
        }
        prev = hash;
    }
    Ok(ChainReport { entries, intact: broken.is_none(), first_broken_id: broken, head: prev })
}

pub fn recent(conn: &Connection, limit: i64) -> Result<Vec<AuditEntry>> {
    let mut stmt = conn.prepare("SELECT id, at, action, entity, entity_id, details, hash FROM audit ORDER BY id DESC LIMIT ?1")?;
    let rows = stmt.query_map([limit], |r| {
        let at: String = r.get(1)?;
        let details: String = r.get(5)?;
        Ok(AuditEntry {
            id: r.get(0)?,
            at: NaiveDateTime::parse_from_str(&at, "%Y-%m-%dT%H:%M:%S%.f").unwrap_or_default(),
            action: r.get(2)?,
            entity: r.get(3)?,
            entity_id: r.get(4)?,
            details: serde_json::from_str(&details).unwrap_or(serde_json::Value::Null),
            hash: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}
