# Moochcy

Agen AI untuk ngoding di HP, ditulis dengan Rust. Masih versi awal (v0.1).

## Bisa apa
- Chat dengan AI yang bisa melihat, membaca, menulis, dan mengedit file
- Menjalankan perintah shell (batas 60 detik)
- Menulis, mengedit, dan menjalankan perintah **selalu minta izin dulu**
- Tampilan web yang pas di layar HP

## Pasang di Android (Termux)
```sh
pkg install rust git
git clone https://github.com/MISYI-qh/moochcy
cd moochcy
git checkout v0.1
cargo install --path .
```

## Jalankan
Pakai API apa saja yang kompatibel dengan format OpenAI dan mendukung tool calling.
```sh
export MOOCHCY_BASE_URL="https://openrouter.ai/api/v1"
export MOOCHCY_API_KEY="api-key-kamu"
export MOOCHCY_MODEL="nama-model"
~/.cargo/bin/moochcy folder-proyek
```
Lalu buka alamat yang muncul di browser HP.

## Keamanan
- Server hanya mendengarkan di `127.0.0.1` dan memakai token acak
- Alat file dibatasi di folder proyek
- Perintah shell **tidak** dikurung di folder proyek, jadi baca dulu sebelum menekan Izinkan
- Isi file yang dibaca AI dikirim ke penyedia API; jangan taruh rahasia di folder proyek

## Belum ada
APK Android, streaming jawaban, simpan riwayat, integrasi git, banyak sesi.
