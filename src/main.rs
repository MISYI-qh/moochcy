mod agent;
mod llm;
mod tools;

use agent::Agent;
use serde_json::{json, Value};
use std::io::Read;
use tiny_http::{Header, Method, Request, Response, Server};

const UI: &str = include_str!("ui.html");

fn main() {
    if let Err(e) = serve() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn serve() -> Result<(), String> {
    let cfg = llm::Config::from_env()?;
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let root = std::fs::canonicalize(dir).map_err(|e| format!("Folder kerja: {e}"))?;
    let port = std::env::var("MOOCHCY_PORT").unwrap_or_else(|_| "7878".into());
    let addr = format!("127.0.0.1:{port}");
    // Hanya bisa diakses dari perangkat ini.
    let server = Server::http(&addr).map_err(|e| e.to_string())?;
    let token = random_token()?;
    println!("Folder kerja: {}", root.display());
    println!("Buka di browser: http://{addr}/#{token}");

    let mut agent = Agent::new(cfg, root);
    for mut req in server.incoming_requests() {
        let (status, kind, body) = handle(&mut req, &mut agent, &addr, &token);
        let mut res = Response::from_string(body).with_status_code(status);
        if let Ok(h) = Header::from_bytes("Content-Type", kind) {
            res.add_header(h);
        }
        let _ = req.respond(res);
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

fn handle(req: &mut Request, agent: &mut Agent, addr: &str, token: &str) -> (u16, &'static str, String) {
    const TEXT: &str = "text/plain; charset=utf-8";
    // Cegah situs lain menyusup lewat DNS rebinding.
    if header(req, "Host") != Some(addr) {
        return (403, TEXT, "Host ditolak".into());
    }
    if *req.method() == Method::Get && req.url() == "/" {
        return (200, "text/html; charset=utf-8", UI.into());
    }
    if *req.method() != Method::Post {
        return (404, TEXT, "Tidak ada".into());
    }
    if header(req, "X-Token") != Some(token) {
        return (401, TEXT, "Token salah".into());
    }
    let mut raw = String::new();
    if req.as_reader().take(1_000_000).read_to_string(&mut raw).is_err() {
        return (400, TEXT, "Permintaan rusak".into());
    }
    let body: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    let reply = match req.url() {
        "/api/chat" => agent.send(body["message"].as_str().unwrap_or("")),
        "/api/decide" => agent.decide(body["id"].as_str().unwrap_or(""), body["allow"] == true),
        _ => return (404, TEXT, "Tidak ada".into()),
    };
    (200, "application/json", reply.to_string())
}
