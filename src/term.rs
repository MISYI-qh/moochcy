//! Terminal sungguhan (PTY), supaya program interaktif seperti vim atau python bisa jalan.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const KEEP: usize = 200_000;

#[derive(Default)]
struct Output {
    data: Vec<u8>,
    /// Posisi byte pertama di `data` sejak terminal dibuka.
    start: usize,
    closed: bool,
}

pub struct Terminal {
    master: File,
    output: Arc<(Mutex<Output>, Condvar)>,
}

impl Terminal {
    pub fn open(root: &Path) -> io::Result<Self> {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty mengisi dua file descriptor; argumen lain boleh null.
        if unsafe { libc::openpty(&mut master, &mut slave, null_mut(), null_mut(), null_mut()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: keduanya baru dibuat dan hanya dimiliki di sini.
        let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        for fd in [&master, &slave] {
            // SAFETY: fd valid. Proses lain tidak boleh mewarisinya.
            unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        }

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "sh".into());
        let mut command = Command::new(shell);
        command
            .current_dir(root)
            .env("TERM", "xterm-256color")
            .env_remove("MOOCHCY_API_KEY")
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        // SAFETY: setsid dan ioctl aman dipanggil di antara fork dan exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        // Command masih memegang sisi slave, lepas supaya EOF bisa terdeteksi.
        drop(command);

        let master = File::from(master);
        let mut reader = master.try_clone()?;
        let output = Arc::new((Mutex::new(Output::default()), Condvar::new()));
        let shared = output.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                let n = reader.read(&mut chunk).unwrap_or(0);
                let Ok(mut out) = shared.0.lock() else { break };
                out.data.extend_from_slice(&chunk[..n]);
                if out.data.len() > KEEP {
                    let cut = out.data.len() - KEEP;
                    out.data.drain(..cut);
                    out.start += cut;
                }
                out.closed = n == 0;
                shared.1.notify_all();
                if n == 0 {
                    break;
                }
            }
            let _ = child.wait();
        });
        Ok(Terminal { master, output })
    }

    pub fn closed(&self) -> bool {
        self.output.0.lock().map(|o| o.closed).unwrap_or(true)
    }

    pub fn write(&self, data: &[u8]) -> io::Result<()> {
        (&self.master).write_all(data)
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let size = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
        // SAFETY: fd valid dan TIOCSWINSZ hanya membaca struct ini.
        unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ as _, &size) };
    }

    /// Tunggu output baru setelah posisi `from`. Mengembalikan (data, posisi berikutnya, selesai).
    pub fn reader(&self) -> impl FnOnce(usize) -> (Vec<u8>, usize, bool) {
        let output = self.output.clone();
        move |from| {
            let empty = (Vec::new(), from, false);
            let Ok(guard) = output.0.lock() else { return empty };
            let wait = Duration::from_secs(20);
            let waiting = |o: &mut Output| !o.closed && o.start + o.data.len() <= from;
            let Ok((out, _)) = output.1.wait_timeout_while(guard, wait, waiting) else { return empty };
            let end = out.start + out.data.len();
            let skip = from.clamp(out.start, end) - out.start;
            (out.data[skip..].to_vec(), end, out.closed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_menjalankan_perintah() {
        let term = Terminal::open(&std::env::temp_dir()).unwrap();
        term.write(b"echo ha$((1+1))lo; exit\n").unwrap();
        let (mut all, mut pos) = (Vec::new(), 0);
        for _ in 0..50 {
            let (data, next, closed) = term.reader()(pos);
            all.extend(data);
            pos = next;
            if closed {
                break;
            }
        }
        assert!(String::from_utf8_lossy(&all).contains("ha2lo"));
    }
}
