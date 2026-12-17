//! Embeds the versioned state rules and form layouts from `rules/` and
//! records build metadata (build number, commit, date) for the About screen.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rules_dir = manifest_dir.join("../../rules");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let mut code = String::new();
    for (kind, sub) in [("STATES", "states"), ("FORMS", "forms")] {
        let dir = rules_dir.join(sub);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<PathBuf> =
            fs::read_dir(&dir).map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
        files.retain(|p| p.extension().is_some_and(|e| e == "json"));
        files.sort();
        writeln!(code, "pub static EMBEDDED_{kind}: &[(&str, &str)] = &[").unwrap();
        for f in &files {
            println!("cargo:rerun-if-changed={}", f.display());
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            writeln!(code, "    ({name:?}, include_str!({:?})),", f.display().to_string()).unwrap();
        }
        writeln!(code, "];").unwrap();
    }
    fs::write(out_dir.join("embedded_rules.rs"), code).unwrap();

    // Build metadata. CI sets SANGBOOK_BUILD_NUMBER from the workflow run number.
    println!("cargo:rerun-if-env-changed=SANGBOOK_BUILD_NUMBER");
    println!("cargo:rerun-if-env-changed=SANGBOOK_COMMIT");
    println!("cargo:rerun-if-env-changed=SANGBOOK_CHANNEL");
    let build = env::var("SANGBOOK_BUILD_NUMBER").unwrap_or_else(|_| "0".into());
    let commit = env::var("SANGBOOK_COMMIT")
        .ok()
        .or_else(|| git(&manifest_dir, &["rev-parse", "--short=10", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    let channel = env::var("SANGBOOK_CHANNEL").unwrap_or_else(|_| "dev".into());
    let date = env::var("SOURCE_DATE_EPOCH").ok().and_then(|s| s.parse::<i64>().ok()).and_then(chrono_like_date).unwrap_or_else(today);
    println!("cargo:rustc-env=SANGBOOK_BUILD_NUMBER={build}");
    println!("cargo:rustc-env=SANGBOOK_COMMIT={commit}");
    println!("cargo:rustc-env=SANGBOOK_CHANNEL={channel}");
    println!("cargo:rustc-env=SANGBOOK_BUILD_DATE={date}");
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    chrono_like_date(secs).unwrap_or_else(|| "unknown".into())
}

/// Civil-from-days (Howard Hinnant) so the build script needs no dependencies.
fn chrono_like_date(secs: i64) -> Option<String> {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    Some(format!("{y:04}-{m:02}-{d:02}"))
}
