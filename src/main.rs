mod agent;
mod api;
mod llm;
mod term;
mod tools;

use agent::Agent;
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

const UI: &str = include_str!("ui.html");
const CSS: &str = include_str!("app.css");
const EDITOR: &str = include_str!("editor.js");

fn main() {
    if let Err(e) = serve() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

struct App {
    agent: Mutex<Agent>,
    root: PathBuf,
    addr: String,
    token: String,
    term: Mutex<Option<term::Terminal>>,
}

fn serve() -> Result<(), String> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let root = std::fs::canonicalize(dir).map_err(|e| format!("Folder kerja: {e}"))?;
    let port = std::env::var("MOOCHCY_PORT").unwrap_or_else(|_| "7878".into());
    let addr = format!("127.0.0.1:{port}");
    // Hanya bisa diakses dari perangkat ini.
    let server = Server::http(&addr).map_err(|e| e.to_string())?;
    let token = random_token()?;
    println!("Folder kerja: {}", root.display());
    println!("Buka di browser: http://{addr}/#{token}");

    let agent = Mutex::new(Agent::new(llm::Config::load(), root.clone()));
    let app = Arc::new(App { agent, root, addr, token, term: Mutex::new(None) });
    for mut req in server.incoming_requests() {
        let app = app.clone();
        // Satu thread per permintaan, supaya editor tidak macet saat AI berpikir.
        std::thread::spawn(move || {
            let (status, kind, body) = handle(&mut req, &app);
            let mut res = Response::from_string(body).with_status_code(status);
            if let Ok(h) = Header::from_bytes("Content-Type", kind) {
                res.add_header(h);
            }
            let _ = req.respond(res);
        });
    }
    Ok(())
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str())
}

const TEXT: &str = "text/plain; charset=utf-8";

fn handle(req: &mut Request, app: &App) -> (u16, &'static str, String) {
    // Cegah situs lain menyusup lewat DNS rebinding.
    if header(req, "Host") != Some(app.addr.as_str()) {
        return (403, TEXT, "Host ditolak".into());
    }
    if *req.method() == Method::Get {
        return match req.url() {
            "/" => (200, "text/html; charset=utf-8", UI.into()),
            "/app.css" => (200, "text/css; charset=utf-8", CSS.into()),
            "/editor.js" => (200, "text/javascript; charset=utf-8", EDITOR.into()),
            _ => (404, TEXT, "Tidak ada".into()),
        };
    }
    if *req.method() != Method::Post {
        return (404, TEXT, "Tidak ada".into());
    }
    if header(req, "X-Token") != Some(app.token.as_str()) {
        return (401, TEXT, "Token salah".into());
    }
    let mut raw = String::new();
    if req.as_reader().take(3_000_000).read_to_string(&mut raw).is_err() {
        return (400, TEXT, "Permintaan rusak".into());
    }
    let body: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    match api::route(req.url(), &body, app) {
        Ok(reply) => (200, "application/json", reply.to_string()),
        Err(e) => (400, TEXT, e),
    }
}
