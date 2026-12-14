# Moochcy

Agen AI untuk ngoding di HP, ditulis dengan Rust. Masih versi awal (v0.1).

## Bisa apa
- Editor kode dengan tab file, warna sintaks, cari/ganti, dan tombol simbol untuk HP
- Daftar file, buat file baru
- Terminal interaktif (shell Termux) dengan tombol Esc, Ctrl, panah, dan git
- AI yang bisa membaca, menulis, mengedit, dan menjalankan perintah, **selalu minta izin** sebelum mengubah
- Setelan AI: OpenAI, Anthropic, Gemini, OpenRouter, Ollama, atau API lain yang kompatibel

## Pasang di Android (Termux)
```sh
pkg install rust git
git clone https://github.com/MISYI-qh/moochcy
cd moochcy
git checkout v0.3
cargo install --path .
```

## Jalankan
```sh
~/.cargo/bin/moochcy folder-proyek
```
Buka alamat yang muncul di browser HP, lalu isi tab Setelan. API key disimpan di
`~/.config/moochcy/config.json`.

## Keamanan
- Server hanya mendengarkan di `127.0.0.1` dan memakai token acak
- Alat file dibatasi di folder proyek
- Terminal punya akses penuh seperti Termux biasa; siapa pun yang punya link bertoken bisa memakainya, jadi jangan dibagikan
- Perintah shell **tidak** dikurung di folder proyek, jadi baca dulu sebelum menekan Izinkan
- Isi file yang dibaca AI dikirim ke penyedia API; jangan taruh rahasia di folder proyek

## Belum ada
APK Android, plugin, streaming jawaban, simpan riwayat, login GitHub dari aplikasi.

## Membangun ulang editor
Hanya perlu kalau mengubah `web/editor.js`: `cd web && npm install && npm run build`.
