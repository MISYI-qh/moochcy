//! Alat yang boleh dipakai agen. Semua file dibatasi di dalam folder kerja.

use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const MAX_OUTPUT: usize = 20_000;
const TIMEOUT: Duration = Duration::from_secs(60);

pub fn definitions() -> Value {
    let tool = |name: &str, desc: &str, keys: &[&str]| {
        let props: serde_json::Map<String, Value> =
            keys.iter().map(|k| (k.to_string(), json!({ "type": "string" }))).collect();
        json!({ "type": "function", "function": {
            "name": name, "description": desc,
            "parameters": { "type": "object", "properties": props, "required": keys }
        }})
    };
    json!([
        tool("list_files", "Lihat isi folder. Pakai \".\" untuk folder kerja.", &["path"]),
        tool("read_file", "Baca isi file teks.", &["path"]),
        tool("write_file", "Buat atau timpa file.", &["path", "content"]),
        tool("edit_file", "Ganti satu potongan teks yang unik di file.", &["path", "old", "new"]),
        tool("run_command", "Jalankan perintah shell di folder kerja.", &["command"]),
    ])
}

/// Alat yang mengubah sesuatu harus disetujui pengguna dulu.
pub fn needs_approval(name: &str) -> bool {
    !matches!(name, "list_files" | "read_file")
}

/// Ubah path relatif jadi path penuh, tolak yang keluar dari folder kerja.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let mut path = root.to_path_buf();
    for part in Path::new(rel).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(p) => {
                path.push(p);
                // Symlink bisa menunjuk ke luar folder kerja.
                if path.symlink_metadata().is_ok() {
                    let real = path.canonicalize().map_err(|_| "Link rusak ditolak")?;
                    if !real.starts_with(root) {
                        return Err("Path keluar dari folder kerja".into());
                    }
                }
            }
            _ => return Err("Path harus relatif dan tanpa \"..\"".into()),
        }
    }
    Ok(path)
}

fn clip(mut s: String) -> String {
    if s.len() > MAX_OUTPUT {
        let mut end = MAX_OUTPUT;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push_str("\n...(dipotong)");
    }
    s
}

pub fn run(root: &Path, name: &str, args: &Value) -> String {
    let result = execute(root, name, args);
    clip(result.unwrap_or_else(|e| format!("ERROR: {e}")))
}

fn execute(root: &Path, name: &str, args: &Value) -> Result<String, String> {
    let arg = |k: &str| args[k].as_str().ok_or(format!("Argumen \"{k}\" tidak ada"));
    let io = |e: std::io::Error| e.to_string();
    match name {
        "list_files" => {
            let mut names = Vec::new();
            for entry in fs::read_dir(resolve(root, arg("path")?)?).map_err(io)? {
                let entry = entry.map_err(io)?;
                let slash = if entry.path().is_dir() { "/" } else { "" };
                names.push(format!("{}{slash}", entry.file_name().to_string_lossy()));
            }
            names.sort();
            Ok(names.join("\n"))
        }
        "read_file" => {
            let path = resolve(root, arg("path")?)?;
            if !path.is_file() {
                return Err("Bukan file biasa".into());
            }
            let mut buf = Vec::new();
            let file = fs::File::open(path).map_err(io)?;
            file.take(MAX_OUTPUT as u64 + 1).read_to_end(&mut buf).map_err(io)?;
            Ok(String::from_utf8_lossy(&buf).into_owned())
        }
        "write_file" => {
            let path = resolve(root, arg("path")?)?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(io)?;
            }
            fs::write(path, arg("content")?).map_err(io)?;
            Ok("File tersimpan".into())
        }
        "edit_file" => {
            let path = resolve(root, arg("path")?)?;
            let text = fs::read_to_string(&path).map_err(io)?;
            let old = arg("old")?;
            if old.is_empty() || text.matches(old).count() != 1 {
                return Err("Teks \"old\" harus muncul tepat satu kali".into());
            }
            fs::write(path, text.replacen(old, arg("new")?, 1)).map_err(io)?;
            Ok("File diubah".into())
        }
        "run_command" => shell(root, arg("command")?),
        _ => Err(format!("Alat tidak dikenal: {name}")),
    }
}

pub fn shell(root: &Path, command: &str) -> Result<String, String> {
    let mut child = Command::new("sh")
        // Gabungkan stderr ke stdout supaya urutannya tetap.
        .args(["-c", "exec 2>&1; eval \"$1\"", "sh", command])
        .current_dir(root)
        // API key jangan sampai bisa dibaca perintah yang dijalankan.
        .env_remove("MOOCHCY_API_KEY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;

    let mut pipe = child.stdout.take().ok_or("Tidak bisa membaca output")?;
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = pipe.read(&mut chunk) {
            if n == 0 || tx.send(chunk[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let start = Instant::now();
    let mut out = Vec::new();
    loop {
        let left = TIMEOUT.saturating_sub(start.elapsed());
        match rx.recv_timeout(left) {
            Ok(bytes) => {
                if out.len() <= MAX_OUTPUT {
                    out.extend(bytes);
                }
                if start.elapsed() < TIMEOUT {
                    continue;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        kill_group(child.id());
        out.extend(b"\n(dihentikan: lewat 60 detik)");
        break;
    }
    // Proses bisa menutup output tapi tetap jalan, jadi tetap diberi batas waktu.
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() >= TIMEOUT {
            kill_group(child.id());
            break child.wait().map_err(|e| e.to_string())?;
        }
        thread::sleep(Duration::from_millis(50));
    };
    Ok(format!("{}\n[{status}]", String::from_utf8_lossy(&out)))
}

fn kill_group(pid: u32) {
    let _ = Command::new("sh").args(["-c", &format!("kill -9 -{pid}")]).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("moochcy-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn tolak_path_keluar_folder() {
        let root = temp("path");
        std::os::unix::fs::symlink("/etc", root.join("link")).ok();
        for bad in ["../x", "/etc/passwd", "a/../../x", "link/passwd"] {
            assert!(resolve(&root, bad).is_err(), "{bad} harus ditolak");
        }
        assert!(resolve(&root, "src/main.rs").is_ok());
    }

    #[test]
    fn tulis_edit_baca() {
        let root = temp("file");
        run(&root, "write_file", &json!({"path": "a/b.txt", "content": "halo dunia"}));
        run(&root, "edit_file", &json!({"path": "a/b.txt", "old": "dunia", "new": "misyi"}));
        assert_eq!(run(&root, "read_file", &json!({"path": "a/b.txt"})), "halo misyi");
    }

    #[test]
    fn perintah_shell() {
        let out = run(&temp("sh"), "run_command", &json!({"command": "echo hai; exit 3"}));
        assert!(out.contains("hai") && out.contains('3'), "{out}");
    }
}
