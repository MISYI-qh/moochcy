//! Klien untuk API chat yang kompatibel dengan format OpenAI.

use serde_json::{json, Value};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Default)]
pub struct Config {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/moochcy/config.json"))
}

impl Config {
    /// Variabel lingkungan menang atas file pengaturan.
    pub fn load() -> Self {
        let saved: Value = file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let get = |env: &str, key: &str| {
            let from_env = std::env::var(env).ok().filter(|v| !v.is_empty());
            from_env.unwrap_or_else(|| saved[key].as_str().unwrap_or("").to_string())
        };
        Config {
            base_url: get("MOOCHCY_BASE_URL", "base_url"),
            api_key: get("MOOCHCY_API_KEY", "api_key"),
            model: get("MOOCHCY_MODEL", "model"),
        }
    }

    /// Simpan dengan izin hanya untuk pemilik, karena berisi API key.
    pub fn save(&self) -> Result<(), String> {
        let path = file().ok_or("HOME tidak diketahui")?;
        let io = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(path.parent().ok_or("Path salah")?).map_err(io)?;
        let data = json!({ "base_url": self.base_url, "api_key": self.api_key, "model": self.model });
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(io)?;
        out.write_all(data.to_string().as_bytes()).map_err(io)
    }
}

/// Kirim percakapan, kembalikan pesan balasan dari model.
pub fn chat(cfg: &Config, messages: &[Value], tools: &Value) -> Result<Value, String> {
    if cfg.base_url.is_empty() || cfg.model.is_empty() {
        return Err("AI belum diatur. Buka tab Setelan.".into());
    }
    let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let mut req = ureq::post(&url).timeout(Duration::from_secs(180));
    if !cfg.api_key.is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", cfg.api_key));
    }
    let body = json!({ "model": cfg.model, "messages": messages, "tools": tools });
    let res: Value = match req.send_json(body) {
        Ok(r) => r.into_json().map_err(|e| format!("Balasan API rusak: {e}"))?,
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            return Err(format!("API error {code}: {}", text.chars().take(500).collect::<String>()));
        }
        Err(e) => return Err(format!("Gagal menghubungi API: {e}")),
    };
    let msg = res["choices"][0]["message"].clone();
    if msg.is_object() {
        Ok(msg)
    } else {
        Err("Balasan API tidak berisi pesan".into())
    }
}
