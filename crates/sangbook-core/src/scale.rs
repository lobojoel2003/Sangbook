//! Legal-for-trade scale input.
//!
//! Most bench scales used by ginseng buyers (A&D, Ohaus, Mettler Toledo,
//! Adam, CAS, Torbal ...) can stream or print readings over RS-232 or a USB
//! virtual serial port. The formats differ but share a shape: an optional
//! stability flag, a signed number and a unit. [`parse_line`] understands
//! the common ones; [`ScaleManager`] runs the port on a background thread
//! and keeps the latest reading for the buying table to poll.

use crate::error::{Error, Result};
use crate::units::{self, WeightUnit};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
#[cfg(feature = "serial")]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stability {
    Stable,
    Motion,
    Overload,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub weight_mg: i64,
    pub unit: WeightUnit,
    /// The value as the scale displayed it, e.g. `0.735 lb`.
    pub display: String,
    pub stability: Stability,
    /// The raw line received from the scale (kept with the purchase record).
    pub raw: String,
    /// Unix milliseconds when the reading arrived.
    pub at_ms: i64,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Parses one line of scale output.
///
/// Recognised shapes include:
/// `ST,GS,+0001.234 lb` (A&D), `US,NT,-0000.50 g`, `S S     12.34 g` (MT-SICS),
/// `S D     12.34 g`, `    0.735 lb  ` (Ohaus print), `+  1.234 kg`,
/// `1.234lb ST`, `OL,GS,+9999.99 g`.
pub fn parse_line(line: &str) -> Option<Reading> {
    let raw = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{2}' || c == '\u{3}').to_string();
    if raw.is_empty() {
        return None;
    }
    let upper = raw.to_ascii_uppercase();

    let mut stability = Stability::Unknown;
    let tokens: Vec<&str> = upper.split([',', ' ', '\t']).filter(|t| !t.is_empty()).collect();
    if upper.starts_with("OL") || upper.starts_with("S +") || upper.starts_with("S -") || upper.contains("OVER") {
        stability = Stability::Overload;
    } else if upper.starts_with("ST") || upper.starts_with("S S") || tokens.last() == Some(&"ST") {
        stability = Stability::Stable;
    } else if upper.starts_with("US")
        || upper.starts_with("S D")
        || upper.starts_with("QT")
        || upper.contains('?')
        || tokens.last() == Some(&"US")
    {
        stability = Stability::Motion;
    }

    // Find a signed decimal number followed (possibly after spaces) by a unit.
    let bytes = upper.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        let starts_decimal = c == '.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
        if c.is_ascii_digit() || starts_decimal || ((c == '+' || c == '-') && i + 1 < bytes.len()) {
            let start = i;
            let mut j = i;
            let mut negative = false;
            if c == '+' || c == '-' {
                negative = c == '-';
                j += 1;
                while j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
            }
            let num_start = j;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            if j > num_start {
                let num = &upper[num_start..j];
                let mut k = j;
                while k < bytes.len() && bytes[k] == b' ' {
                    k += 1;
                }
                let mut u_end = k;
                while u_end < bytes.len() && (bytes[u_end].is_ascii_alphabetic() || bytes[u_end] == b'#') {
                    u_end += 1;
                }
                let unit_txt = &upper[k..u_end];
                if let (Ok(v), Some(unit)) = (num.parse::<f64>(), WeightUnit::parse(unit_txt)) {
                    let value = if negative { -v } else { v };
                    let mg = units::to_mg(value, unit);
                    let display =
                        format!("{} {}", raw[num_start..j].trim_start_matches('0').to_string().replace_with_zero(), unit.symbol());
                    let display = if negative { format!("-{display}") } else { display };
                    return Some(Reading { weight_mg: mg, unit, display, stability, raw, at_ms: now_ms() });
                }
            }
            i = if j > start { j } else { start + 1 };
        } else {
            i += 1;
        }
    }
    None
}

trait ZeroFix {
    fn replace_with_zero(self) -> String;
}
impl ZeroFix for String {
    fn replace_with_zero(self) -> String {
        if self.is_empty() || self.starts_with('.') {
            format!("0{self}")
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    /// Weights are typed in by hand.
    #[default]
    Manual,
    /// A scale on a serial / USB-serial port.
    Serial,
    /// A simulated scale for training and demos.
    Simulated,
}

/// The dealer's scale and its legal-for-trade paperwork.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScaleConfig {
    pub mode: ScaleMode,
    pub port: Option<String>,
    pub baud: u32,
    /// Sent to poll scales that do not stream (e.g. `P` for Ohaus, `SI` for MT-SICS, `Q` for A&D).
    pub poll_command: Option<String>,
    pub poll_interval_ms: u64,
    pub make_model: Option<String>,
    pub serial_number: Option<String>,
    pub legal_for_trade: bool,
    /// NTEP Certificate of Conformance number.
    pub ntep_cc: Option<String>,
    pub inspected_on: Option<NaiveDate>,
    pub inspection_expires: Option<NaiveDate>,
}

impl Default for ScaleConfig {
    fn default() -> Self {
        ScaleConfig {
            mode: ScaleMode::Manual,
            port: None,
            baud: 9600,
            poll_command: None,
            poll_interval_ms: 300,
            make_model: None,
            serial_number: None,
            legal_for_trade: false,
            ntep_cc: None,
            inspected_on: None,
            inspection_expires: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortInfo {
    pub name: String,
    pub kind: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScaleStatus {
    pub mode: ScaleMode,
    pub connected: bool,
    pub port: Option<String>,
    pub reading: Option<Reading>,
    pub age_ms: Option<i64>,
    pub error: Option<String>,
}

#[derive(Default)]
struct Shared {
    connected: bool,
    reading: Option<Reading>,
    error: Option<String>,
    /// Simulated scale: target weight and the time it was placed.
    sim: Option<(i64, i64)>,
}

/// Owns the scale connection.
pub struct ScaleManager {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    config: Mutex<ScaleConfig>,
}

impl Default for ScaleManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ScaleManager {
    pub fn new() -> Self {
        ScaleManager {
            shared: Arc::new(Mutex::new(Shared::default())),
            stop: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
            config: Mutex::new(ScaleConfig::default()),
        }
    }

    pub fn list_ports() -> Vec<PortInfo> {
        #[cfg(feature = "serial")]
        {
            serialport::available_ports()
                .map(|ports| {
                    ports
                        .into_iter()
                        .map(|p| {
                            let (kind, description) = match p.port_type {
                                serialport::SerialPortType::UsbPort(u) => (
                                    "usb".to_string(),
                                    Some([u.manufacturer, u.product].into_iter().flatten().collect::<Vec<_>>().join(" "))
                                        .filter(|s| !s.is_empty()),
                                ),
                                serialport::SerialPortType::BluetoothPort => ("bluetooth".into(), None),
                                serialport::SerialPortType::PciPort => ("pci".into(), None),
                                serialport::SerialPortType::Unknown => ("serial".into(), None),
                            };
                            PortInfo { name: p.port_name, kind, description }
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
        #[cfg(not(feature = "serial"))]
        {
            Vec::new()
        }
    }

    /// Applies `config`, (re)starting the reader as needed.
    pub fn apply(&self, config: ScaleConfig) -> Result<()> {
        self.disconnect();
        *self.config.lock().unwrap() = config.clone();
        match config.mode {
            ScaleMode::Manual => Ok(()),
            ScaleMode::Simulated => {
                let mut s = self.shared.lock().unwrap();
                s.connected = true;
                s.error = None;
                s.sim = Some((0, now_ms() - 5_000));
                Ok(())
            }
            ScaleMode::Serial => self.connect_serial(config),
        }
    }

    #[cfg(feature = "serial")]
    fn connect_serial(&self, config: ScaleConfig) -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        let port_name = config.port.clone().ok_or_else(|| Error::Scale("choose the scale's port first".into()))?;
        let port = serialport::new(&port_name, config.baud)
            .timeout(Duration::from_millis(250))
            .open()
            .map_err(|e| Error::Scale(format!("could not open {port_name}: {e}")))?;
        let mut writer = port.try_clone().map_err(|e| Error::Scale(e.to_string()))?;
        self.stop.store(false, Ordering::SeqCst);
        {
            let mut s = self.shared.lock().unwrap();
            s.connected = true;
            s.error = None;
            s.reading = None;
        }
        let shared = self.shared.clone();
        let stop = self.stop.clone();
        let poll = config.poll_command.clone().filter(|p| !p.trim().is_empty());
        let interval = Duration::from_millis(config.poll_interval_ms.clamp(100, 5_000));
        let handle = std::thread::Builder::new()
            .name("sangbook-scale".into())
            .spawn(move || {
                let mut reader = BufReader::new(port);
                let mut last_poll = std::time::Instant::now() - interval;
                let mut line = Vec::new();
                while !stop.load(Ordering::SeqCst) {
                    if let Some(cmd) = &poll {
                        if last_poll.elapsed() >= interval {
                            let _ = writer.write_all(format!("{}\r\n", cmd.trim()).as_bytes());
                            last_poll = std::time::Instant::now();
                        }
                    }
                    line.clear();
                    match reader.read_until(b'\n', &mut line) {
                        Ok(0) => {}
                        Ok(_) => {
                            let text = String::from_utf8_lossy(&line);
                            for part in text.split('\r') {
                                if let Some(r) = parse_line(part) {
                                    let mut s = shared.lock().unwrap();
                                    s.reading = Some(r);
                                    s.error = None;
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(e) => {
                            let mut s = shared.lock().unwrap();
                            s.error = Some(format!("scale disconnected: {e}"));
                            s.connected = false;
                            break;
                        }
                    }
                }
            })
            .map_err(|e| Error::Scale(e.to_string()))?;
        *self.worker.lock().unwrap() = Some(handle);
        Ok(())
    }

    #[cfg(not(feature = "serial"))]
    fn connect_serial(&self, _config: ScaleConfig) -> Result<()> {
        Err(Error::Scale("this build cannot read serial scales".into()))
    }

    pub fn disconnect(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.worker.lock().unwrap().take() {
            let _ = h.join();
        }
        let mut s = self.shared.lock().unwrap();
        s.connected = false;
        s.reading = None;
        s.sim = None;
    }

    /// Places `weight_mg` on the simulated scale; it settles after ~0.7 s.
    pub fn simulate(&self, weight_mg: i64) -> Result<()> {
        if self.config.lock().unwrap().mode != ScaleMode::Simulated {
            return Err(Error::Scale("the simulated scale is not selected".into()));
        }
        self.shared.lock().unwrap().sim = Some((weight_mg.max(0), now_ms()));
        Ok(())
    }

    pub fn config(&self) -> ScaleConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn status(&self) -> ScaleStatus {
        let mode = self.config.lock().unwrap().mode;
        let port = self.config.lock().unwrap().port.clone();
        let mut s = self.shared.lock().unwrap();
        if mode == ScaleMode::Simulated {
            if let Some((target, placed)) = s.sim {
                let elapsed = now_ms() - placed;
                let (mg, stability) = if elapsed < 700 {
                    // Wobble toward the target while "settling".
                    let wobble = ((elapsed as f64 / 70.0).sin() * 0.04 * (700 - elapsed) as f64 / 700.0) * target as f64;
                    (target + wobble as i64, Stability::Motion)
                } else {
                    (target, Stability::Stable)
                };
                let lb = units::mg_to_lb(mg);
                let flag = if stability == Stability::Stable { "ST" } else { "US" };
                let raw = format!("{flag},GS,+{lb:09.3} lb");
                s.reading = parse_line(&raw).map(|mut r| {
                    r.weight_mg = mg;
                    r
                });
            }
        }
        let now = now_ms();
        ScaleStatus {
            mode,
            connected: s.connected,
            port,
            age_ms: s.reading.as_ref().map(|r| now - r.at_ms),
            reading: s.reading.clone(),
            error: s.error.clone(),
        }
    }
}

impl Drop for ScaleManager {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Reading {
        parse_line(s).unwrap_or_else(|| panic!("no reading in {s:?}"))
    }

    #[test]
    fn and_format() {
        let r = p("ST,GS,+0001.234 lb\r\n");
        assert_eq!(r.stability, Stability::Stable);
        assert_eq!(r.unit, WeightUnit::Lb);
        assert_eq!(r.weight_mg, units::to_mg(1.234, WeightUnit::Lb));
        assert_eq!(r.display, "1.234 lb");
        let r = p("US,NT,-0000.50 g");
        assert_eq!(r.stability, Stability::Motion);
        assert_eq!(r.weight_mg, -500);
        assert_eq!(p("OL,GS,+9999.99 g").stability, Stability::Overload);
    }

    #[test]
    fn mettler_sics() {
        let r = p("S S     12.34 g");
        assert_eq!(r.stability, Stability::Stable);
        assert_eq!(r.weight_mg, 12_340);
        assert_eq!(p("S D     12.30 g").stability, Stability::Motion);
    }

    #[test]
    fn plain_print_and_suffix_flags() {
        let r = p("    0.735 lb  ");
        assert_eq!(r.stability, Stability::Unknown);
        assert_eq!(r.weight_mg, units::to_mg(0.735, WeightUnit::Lb));
        assert_eq!(p("+  1.234 kg").weight_mg, 1_234_000);
        assert_eq!(p("1.234lb ST").stability, Stability::Stable);
        assert_eq!(p("11.76 oz").unit, WeightUnit::Oz);
        assert_eq!(p("  .500 lb").display, "0.500 lb");
    }

    #[test]
    fn ignores_noise() {
        assert!(parse_line("").is_none());
        assert!(parse_line("TARE").is_none());
        assert!(parse_line("12.5").is_none());
        assert!(parse_line("ZERO 0 pieces").is_none());
    }

    #[test]
    fn simulated_scale_settles() {
        let m = ScaleManager::new();
        m.apply(ScaleConfig { mode: ScaleMode::Simulated, ..Default::default() }).unwrap();
        m.simulate(333_000).unwrap();
        let first = m.status();
        assert!(first.connected);
        assert_eq!(first.reading.unwrap().stability, Stability::Motion);
        m.shared.lock().unwrap().sim = Some((333_000, now_ms() - 1_000));
        let settled = m.status().reading.unwrap();
        assert_eq!(settled.stability, Stability::Stable);
        assert_eq!(settled.weight_mg, 333_000);
    }
}
