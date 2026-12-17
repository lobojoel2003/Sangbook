//! A localhost HTTP bridge to the command API, for running the interface in a
//! browser during development and in end-to-end tests.
//!
//! It binds to 127.0.0.1 only and is not part of the desktop app.

use clap::Args;
use sangbook_core::api::{App, AppConfig};
use sangbook_core::db::keyring::KdfParams;
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Response, Server};

#[derive(Args)]
pub struct BridgeArgs {
    /// Folder for the ledger (created if missing).
    #[arg(long, default_value = ".sangbook-dev")]
    data_dir: PathBuf,
    #[arg(long, default_value_t = 1421)]
    port: u16,
    /// Seed a fictional demo ledger if the folder is empty.
    #[arg(long)]
    demo: bool,
    /// Passphrase for the demo ledger.
    #[arg(long, default_value = "ginseng demo")]
    passphrase: String,
    /// Pin the clock, e.g. 2026-12-17T14:20:00 (tests and screenshots).
    #[arg(long)]
    now: Option<String>,
    /// Use fast key derivation (throwaway ledgers only).
    #[arg(long)]
    fast_kdf: bool,
    /// Also serve a built interface (e.g. `dist`) from this folder.
    #[arg(long)]
    r#static: Option<PathBuf>,
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header")
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

pub fn serve(args: BridgeArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut cfg = AppConfig::new(&args.data_dir);
    cfg.shell = "bridge".into();
    if args.fast_kdf || args.demo {
        cfg.kdf = KdfParams::fast();
    }
    if let Some(n) = &args.now {
        cfg.fixed_now = Some(
            chrono::NaiveDateTime::parse_from_str(n, "%Y-%m-%dT%H:%M:%S")
                .or_else(|_| chrono::NaiveDateTime::parse_from_str(n, "%Y-%m-%dT%H:%M"))?,
        );
    }
    let app = App::new(cfg)?;
    if args.demo && !sangbook_core::db::ledger_exists(&args.data_dir) {
        let rec = sangbook_core::demo::seed(&app, &args.passphrase)?;
        log::info!("seeded a demo ledger in {} (passphrase {:?}, recovery key {rec})", args.data_dir.display(), args.passphrase);
        app.call("lock", serde_json::json!({})).ok();
    }
    let addr = format!("127.0.0.1:{}", args.port);
    let server = Server::http(&addr).map_err(|e| format!("could not listen on {addr}: {e}"))?;
    log::info!("Sangbook bridge on http://{addr} (development only; data in {})", args.data_dir.display());

    for mut req in server.incoming_requests() {
        let url = req.url().split('?').next().unwrap_or("/").to_string();
        let cors = [
            header("Access-Control-Allow-Origin", "*"),
            header("Access-Control-Allow-Headers", "content-type"),
            header("Access-Control-Allow-Methods", "POST, GET, OPTIONS"),
        ];
        if *req.method() == Method::Options {
            let mut r = Response::empty(204);
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
            continue;
        }
        if url == "/health" {
            let _ = req.respond(Response::from_string("ok"));
            continue;
        }
        if let Some(cmd) = url.strip_prefix("/api/") {
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            let args_json: serde_json::Value =
                if body.trim().is_empty() { serde_json::json!({}) } else { serde_json::from_str(&body).unwrap_or(serde_json::json!({})) };
            let started = std::time::Instant::now();
            let (status, payload) = match app.call(cmd, args_json) {
                Ok(v) => (200, serde_json::json!({ "ok": v })),
                Err(e) => (200, serde_json::json!({ "error": e })),
            };
            log::debug!("{cmd} in {:?}", started.elapsed());
            let mut r =
                Response::from_string(payload.to_string()).with_status_code(status).with_header(header("Content-Type", "application/json"));
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
            continue;
        }
        if let Some(root) = &args.r#static {
            let rel = url.trim_start_matches('/');
            let mut path = root.join(if rel.is_empty() { "index.html" } else { rel });
            if rel.contains("..") || !path.is_file() {
                path = root.join("index.html");
            }
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let _ = req.respond(Response::from_data(bytes).with_header(header("Content-Type", mime(&path))));
                }
                Err(_) => {
                    let _ = req.respond(Response::from_string("not found").with_status_code(404));
                }
            }
            continue;
        }
        let _ = req.respond(Response::from_string("Sangbook bridge: POST /api/<command>").with_status_code(404));
    }
    Ok(())
}
