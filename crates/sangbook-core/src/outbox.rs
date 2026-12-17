//! Sends queued text receipts when the buying table is back online.
//!
//! Receipts are queued in the encrypted ledger first, so nothing is lost when
//! there is no signal at the buying table. `send_pending` delivers them
//! through a Twilio-compatible SMS API when a connection is available.

use crate::db::{OutboxItem, SmsConfig, Store};
use crate::error::{Error, Result};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct SendReport {
    pub attempted: usize,
    pub sent: usize,
    pub failed: usize,
    pub offline: bool,
    pub errors: Vec<String>,
}

pub enum Outcome {
    Sent,
    /// No connection: keep it queued.
    Offline(String),
    Rejected(String),
}

pub trait SmsGateway {
    fn send(&self, cfg: &SmsConfig, to: &str, body: &str) -> Outcome;
}

/// Twilio's REST API (`/2010-04-01/Accounts/{sid}/Messages.json`).
pub struct Twilio;

impl SmsGateway for Twilio {
    #[cfg(feature = "net")]
    fn send(&self, cfg: &SmsConfig, to: &str, body: &str) -> Outcome {
        use base64::Engine as _;
        let (Some(sid), Some(token), Some(from)) = (cfg.account_sid.as_deref(), cfg.auth_token.as_deref(), cfg.from_number.as_deref())
        else {
            return Outcome::Rejected("texting is not configured".into());
        };
        let url = format!("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json");
        let auth = base64::engine::general_purpose::STANDARD.encode(format!("{sid}:{token}"));
        let res = ureq::post(&url).set("Authorization", &format!("Basic {auth}")).timeout(std::time::Duration::from_secs(20)).send_form(&[
            ("To", to),
            ("From", from),
            ("Body", body),
        ]);
        match res {
            Ok(_) => Outcome::Sent,
            Err(ureq::Error::Status(code, r)) => Outcome::Rejected(format!(
                "SMS gateway answered {code}: {}",
                r.into_string().unwrap_or_default().chars().take(200).collect::<String>()
            )),
            Err(ureq::Error::Transport(t)) => Outcome::Offline(t.to_string()),
        }
    }

    #[cfg(not(feature = "net"))]
    fn send(&self, _cfg: &SmsConfig, _to: &str, _body: &str) -> Outcome {
        Outcome::Rejected("this build cannot send texts".into())
    }
}

pub fn send_pending(store: &Store, gateway: &dyn SmsGateway) -> Result<SendReport> {
    let cfg = store.sms_config()?;
    if !cfg.enabled {
        return Err(Error::invalid("texting is turned off; set it up in Settings → Receipts"));
    }
    let mut report = SendReport::default();
    let pending: Vec<OutboxItem> = store.outbox(true)?.into_iter().filter(|m| m.attempts < 8).collect();
    for m in pending.into_iter().rev() {
        report.attempted += 1;
        match gateway.send(&cfg, &m.recipient, &m.body) {
            Outcome::Sent => {
                store.mark_message(m.id, true, None)?;
                report.sent += 1;
            }
            Outcome::Offline(e) => {
                report.offline = true;
                report.errors.push(e);
                break;
            }
            Outcome::Rejected(e) => {
                store.mark_message(m.id, false, Some(&e))?;
                report.failed += 1;
                report.errors.push(e);
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake(RefCell<Vec<&'static str>>);
    impl SmsGateway for Fake {
        fn send(&self, _c: &SmsConfig, _to: &str, _b: &str) -> Outcome {
            match self.0.borrow_mut().remove(0) {
                "ok" => Outcome::Sent,
                "off" => Outcome::Offline("no route".into()),
                _ => Outcome::Rejected("bad number".into()),
            }
        }
    }

    #[test]
    fn offline_keeps_messages_queued() {
        let (_d, store) = crate::db::tests::new_store();
        assert!(send_pending(&store, &Fake(RefCell::new(vec![]))).is_err(), "disabled");
        store.set_sms_config(&SmsConfig { enabled: true, ..Default::default() }).unwrap();
        store.queue_message("sms", "+16065550100", "one", None).unwrap();
        store.queue_message("sms", "+16065550101", "two", None).unwrap();
        store.queue_message("sms", "+16065550102", "three", None).unwrap();
        let r = send_pending(&store, &Fake(RefCell::new(vec!["ok", "bad", "off"]))).unwrap();
        assert_eq!((r.sent, r.failed, r.offline), (1, 1, true));
        let pending = store.outbox(true).unwrap();
        assert_eq!(pending.len(), 2, "rejected + still queued");
        let r = send_pending(&store, &Fake(RefCell::new(vec!["ok", "ok"]))).unwrap();
        assert_eq!(r.sent, 2);
        assert!(store.outbox(true).unwrap().is_empty());
    }
}
