//! Envelope encryption for the ledger key.
//!
//! The SQLCipher database is encrypted with a random 256-bit data key. That
//! key is stored only in wrapped form, once per unlock method:
//!
//! * a **passphrase** slot (Argon2id → XChaCha20-Poly1305), and
//! * a **recovery key** slot, for the 32-character key printed at setup.
//!
//! Changing the passphrase re-wraps the data key without re-encrypting the
//! ledger, and a dealer who forgets the passphrase can still reach five years
//! of records with the recovery key.

use crate::error::{Error, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::path::Path;
use zeroize::Zeroizing;

pub type DataKey = Zeroizing<[u8; 32]>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    /// OWASP-recommended Argon2id settings (64 MiB, 3 passes).
    fn default() -> Self {
        KdfParams { m_cost_kib: 64 * 1024, t_cost: 3, p_cost: 1 }
    }
}

impl KdfParams {
    /// Cheap settings for tests and throwaway demo ledgers only.
    pub fn fast() -> Self {
        KdfParams { m_cost_kib: 1024, t_cost: 1, p_cost: 1 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    Passphrase,
    Recovery,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    pub kind: SlotKind,
    pub kdf: KdfParams,
    pub salt: String,
    pub nonce: String,
    pub wrapped: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyring {
    pub format: String,
    pub version: u32,
    pub created_at: String,
    pub slots: Vec<Slot>,
}

const FORMAT: &str = "sangbook-keyring";

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("operating system RNG");
    b
}

fn derive(secret: &[u8], salt: &[u8], kdf: KdfParams) -> Result<Zeroizing<[u8; 32]>> {
    let params = argon2::Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32)).map_err(|e| Error::Crypto(e.to_string()))?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon.hash_password_into(secret, salt, out.as_mut()).map_err(|e| Error::Crypto(e.to_string()))?;
    Ok(out)
}

fn aad(kind: SlotKind) -> Vec<u8> {
    format!("{FORMAT}:v1:{kind:?}").into_bytes()
}

fn wrap(kind: SlotKind, secret: &[u8], data_key: &DataKey, kdf: KdfParams) -> Result<Slot> {
    let salt: [u8; 16] = random();
    let nonce: [u8; 24] = random();
    let kek = derive(secret, &salt, kdf)?;
    let cipher = XChaCha20Poly1305::new_from_slice(kek.as_ref()).map_err(|e| Error::Crypto(e.to_string()))?;
    let wrapped = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: data_key.as_ref(), aad: &aad(kind) })
        .map_err(|_| Error::Crypto("could not wrap the ledger key".into()))?;
    Ok(Slot { kind, kdf, salt: B64.encode(salt), nonce: B64.encode(nonce), wrapped: B64.encode(wrapped) })
}

fn unwrap_slot(slot: &Slot, secret: &[u8]) -> Result<DataKey> {
    let salt = B64.decode(&slot.salt).map_err(|_| Error::Crypto("damaged keyring".into()))?;
    let nonce = B64.decode(&slot.nonce).map_err(|_| Error::Crypto("damaged keyring".into()))?;
    let wrapped = B64.decode(&slot.wrapped).map_err(|_| Error::Crypto("damaged keyring".into()))?;
    if nonce.len() != 24 {
        return Err(Error::Crypto("damaged keyring".into()));
    }
    let kek = derive(secret, &salt, slot.kdf)?;
    let cipher = XChaCha20Poly1305::new_from_slice(kek.as_ref()).map_err(|e| Error::Crypto(e.to_string()))?;
    let plain = Zeroizing::new(
        cipher.decrypt(XNonce::from_slice(&nonce), Payload { msg: &wrapped, aad: &aad(slot.kind) }).map_err(|_| Error::BadCredentials)?,
    );
    if plain.len() != 32 {
        return Err(Error::Crypto("damaged keyring".into()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&plain);
    Ok(key)
}

/// A new recovery key: 160 random bits as eight groups of four base32 characters.
pub fn new_recovery_key() -> String {
    let raw: [u8; 20] = random();
    let s = data_encoding::BASE32_NOPAD.encode(&raw);
    s.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join("-")
}

/// Canonical form of a typed recovery key (case, spaces, dashes and look-alikes forgiven).
pub fn normalize_recovery_key(s: &str) -> Option<String> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            '0' => 'O',
            '1' => 'I',
            '8' => 'B',
            other => other,
        })
        .collect();
    (cleaned.len() == 32 && cleaned.chars().all(|c| c.is_ascii_uppercase() || ('2'..='7').contains(&c))).then_some(cleaned)
}

pub fn validate_passphrase(p: &str) -> Result<()> {
    if p.chars().count() < 8 {
        return Err(Error::invalid("use a passphrase of at least 8 characters"));
    }
    if p.trim().is_empty() {
        return Err(Error::invalid("the passphrase cannot be blank"));
    }
    Ok(())
}

impl Keyring {
    /// Creates a keyring around a fresh data key. Returns the recovery key to show once.
    pub fn create(passphrase: &str, kdf: KdfParams) -> Result<(Keyring, DataKey, String)> {
        validate_passphrase(passphrase)?;
        let data_key: DataKey = Zeroizing::new(random());
        let recovery = new_recovery_key();
        let rec_norm = normalize_recovery_key(&recovery).expect("well-formed");
        let rec_kdf = KdfParams { m_cost_kib: kdf.m_cost_kib.min(16 * 1024), t_cost: 1, p_cost: 1 };
        let ring = Keyring {
            format: FORMAT.into(),
            version: 1,
            created_at: chrono::Utc::now().to_rfc3339(),
            slots: vec![
                wrap(SlotKind::Passphrase, passphrase.as_bytes(), &data_key, kdf)?,
                wrap(SlotKind::Recovery, rec_norm.as_bytes(), &data_key, rec_kdf)?,
            ],
        };
        Ok((ring, data_key, recovery))
    }

    /// Unwraps the data key with a passphrase or a recovery key.
    pub fn unlock(&self, secret: &str) -> Result<(DataKey, SlotKind)> {
        if let Some(rec) = normalize_recovery_key(secret) {
            for slot in self.slots.iter().filter(|s| s.kind == SlotKind::Recovery) {
                if let Ok(k) = unwrap_slot(slot, rec.as_bytes()) {
                    return Ok((k, SlotKind::Recovery));
                }
            }
        }
        for slot in self.slots.iter().filter(|s| s.kind == SlotKind::Passphrase) {
            if let Ok(k) = unwrap_slot(slot, secret.as_bytes()) {
                return Ok((k, SlotKind::Passphrase));
            }
        }
        Err(Error::BadCredentials)
    }

    pub fn set_passphrase(&mut self, data_key: &DataKey, passphrase: &str, kdf: KdfParams) -> Result<()> {
        validate_passphrase(passphrase)?;
        let slot = wrap(SlotKind::Passphrase, passphrase.as_bytes(), data_key, kdf)?;
        self.slots.retain(|s| s.kind != SlotKind::Passphrase);
        self.slots.insert(0, slot);
        Ok(())
    }

    /// Replaces the recovery key; the old one stops working.
    pub fn rotate_recovery(&mut self, data_key: &DataKey) -> Result<String> {
        let recovery = new_recovery_key();
        let rec_norm = normalize_recovery_key(&recovery).expect("well-formed");
        let kdf = self.slots.iter().find(|s| s.kind == SlotKind::Recovery).map(|s| s.kdf).unwrap_or_default();
        let slot = wrap(SlotKind::Recovery, rec_norm.as_bytes(), data_key, kdf)?;
        self.slots.retain(|s| s.kind != SlotKind::Recovery);
        self.slots.push(slot);
        Ok(recovery)
    }

    pub fn load(path: &Path) -> Result<Keyring> {
        let text = std::fs::read_to_string(path)?;
        let ring: Keyring = serde_json::from_str(&text)?;
        if ring.format != FORMAT || ring.version != 1 {
            return Err(Error::Crypto("unsupported keyring format".into()));
        }
        Ok(ring)
    }

    /// Writes atomically (temp file + rename) so a crash cannot leave half a keyring.
    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passphrase_and_recovery_both_unlock() {
        let (ring, key, recovery) = Keyring::create("correct horse battery", KdfParams::fast()).unwrap();
        let (k1, via1) = ring.unlock("correct horse battery").unwrap();
        assert_eq!(*k1, *key);
        assert_eq!(via1, SlotKind::Passphrase);
        let typed = recovery.to_lowercase().replace('-', " ");
        let (k2, via2) = ring.unlock(&typed).unwrap();
        assert_eq!(*k2, *key);
        assert_eq!(via2, SlotKind::Recovery);
        assert!(matches!(ring.unlock("wrong passphrase"), Err(Error::BadCredentials)));
    }

    #[test]
    fn changing_passphrase_keeps_the_data_key() {
        let (mut ring, key, _) = Keyring::create("first passphrase", KdfParams::fast()).unwrap();
        ring.set_passphrase(&key, "second passphrase", KdfParams::fast()).unwrap();
        assert!(ring.unlock("first passphrase").is_err());
        assert_eq!(*ring.unlock("second passphrase").unwrap().0, *key);
        let new_rec = ring.rotate_recovery(&key).unwrap();
        assert_eq!(*ring.unlock(&new_rec).unwrap().0, *key);
    }

    #[test]
    fn recovery_keys_are_well_formed() {
        let k = new_recovery_key();
        assert_eq!(k.len(), 39);
        assert_eq!(k.matches('-').count(), 7);
        assert!(normalize_recovery_key(&k).is_some());
        assert!(normalize_recovery_key("not a key").is_none());
        assert!(validate_passphrase("short").is_err());
    }

    #[test]
    fn keyring_round_trips_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let (ring, key, _) = Keyring::create("on disk passphrase", KdfParams::fast()).unwrap();
        let p = dir.path().join("keyring.json");
        ring.save(&p).unwrap();
        let loaded = Keyring::load(&p).unwrap();
        assert_eq!(*loaded.unlock("on disk passphrase").unwrap().0, *key);
    }
}
