//! Endpoint untuk editor, file, terminal, setelan, dan chat.

use crate::term::Terminal;
use crate::{tools, App};
use serde_json::{json, Value};
use std::fs;

const MAX_FILE: u64 = 1_000_000;

pub fn route(url: &str, body: &Value, app: &App) -> Result<Value, String> {
    let text = |k: &str| body[k].as_str().unwrap_or("");
    let io = |e: std::io::Error| e.to_string();
    let agent = || app.agent.lock().map_err(|_| "Agen rusak, jalankan ulang Moochcy".to_string());
    Ok(match url {
        "/api/chat" => agent()?.send(text("message")),
        "/api/decide" => agent()?.decide(text("id"), body["allow"] == true),
        "/api/list" => {
            let mut items = Vec::new();
            for entry in fs::read_dir(tools::resolve(&app.root, text("path"))?).map_err(io)? {
                let entry = entry.map_err(io)?;
                let name = entry.file_name().to_string_lossy().into_owned();
                items.push((!entry.path().is_dir(), name));
            }
            items.sort();
            json!(items.iter().map(|(file, n)| json!({ "name": n, "dir": !file })).collect::<Vec<_>>())
        }
        "/api/read" => {
            let path = tools::resolve(&app.root, text("path"))?;
            let meta = fs::metadata(&path).map_err(io)?;
            if !meta.is_file() || meta.len() > MAX_FILE {
                return Err("Hanya file biasa di bawah 1 MB".into());
            }
            // File bukan teks ditolak supaya tidak rusak saat disimpan lagi.
            let content = String::from_utf8(fs::read(path).map_err(io)?).map_err(|_| "Ini bukan file teks")?;
            json!({ "content": content })
        }
        "/api/save" => {
            let content = body["content"].as_str().ok_or("Isi file tidak ada")?;
            let path = tools::resolve(&app.root, text("path"))?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(io)?;
            }
            fs::write(path, content).map_err(io)?;
            json!({})
        }
        // Terminal diketik sendiri oleh pengguna, jadi tidak perlu izin.
        "/api/term/input" => {
            with_term(app, |t| t.write(text("data").as_bytes()).map_err(io))?;
            json!({})
        }
        "/api/term/resize" => {
            let size = |k: &str| body[k].as_u64().unwrap_or(0).clamp(2, 500) as u16;
            with_term(app, |t| {
                t.resize(size("cols"), size("rows"));
                Ok(())
            })?;
            json!({})
        }
        "/api/term/read" => {
            // Kunci dilepas sebelum menunggu, supaya input tetap bisa masuk.
            let wait = with_term(app, |t| Ok(t.reader()))?;
            let (data, next, closed) = wait(body["from"].as_u64().unwrap_or(0) as usize);
            json!({ "data": data, "next": next, "closed": closed })
        }
        "/api/term/restart" => {
            let mut slot = app.term.lock().map_err(|_| "Terminal rusak")?;
            if slot.as_ref().is_some_and(|t| t.closed()) {
                *slot = None;
            }
            json!({})
        }
        "/api/config" => {
            let mut agent = agent()?;
            if body["base_url"].is_string() {
                let base = text("base_url").trim().to_string();
                if !base.is_empty() && !base.starts_with("https://") && !base.starts_with("http://127.0.0.1") {
                    return Err("URL harus https".into());
                }
                let mut cfg = agent.cfg.clone();
                // Key lama tidak boleh terkirim ke penyedia lain.
                if base != cfg.base_url {
                    cfg.api_key.clear();
                }
                if !text("api_key").is_empty() {
                    cfg.api_key = text("api_key").trim().to_string();
                }
                cfg.base_url = base;
                cfg.model = text("model").trim().to_string();
                cfg.save()?;
                agent.cfg = cfg;
            }
            // API key tidak pernah dikirim balik ke browser.
            let cfg = &agent.cfg;
            json!({ "base_url": cfg.base_url, "model": cfg.model, "has_key": !cfg.api_key.is_empty() })
        }
        _ => return Err("Tidak ada".into()),
    })
}

/// Terminal dibuka saat pertama kali dipakai.
fn with_term<T>(app: &App, f: impl FnOnce(&Terminal) -> Result<T, String>) -> Result<T, String> {
    let mut slot = app.term.lock().map_err(|_| "Terminal rusak")?;
    if slot.is_none() {
        *slot = Some(Terminal::open(&app.root).map_err(|e| format!("Gagal membuka terminal: {e}"))?);
    }
    f(slot.as_ref().ok_or("Terminal belum siap")?)
}
