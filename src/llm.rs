//! Klien untuk API chat yang kompatibel dengan format OpenAI.

use serde_json::{json, Value};
use std::time::Duration;

pub struct Config {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Ok(Config {
            base_url: get("MOOCHCY_BASE_URL").ok_or("MOOCHCY_BASE_URL belum diisi")?,
            api_key: get("MOOCHCY_API_KEY").unwrap_or_default(),
            model: get("MOOCHCY_MODEL").ok_or("MOOCHCY_MODEL belum diisi")?,
        })
    }
}

/// Kirim percakapan, kembalikan pesan balasan dari model.
pub fn chat(cfg: &Config, messages: &[Value], tools: &Value) -> Result<Value, String> {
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
