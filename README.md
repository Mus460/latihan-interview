# Latihan Interview

Klik dua kali `latihan-interview.exe`. Halamannya terbuka di http://127.0.0.1:7788. Tutup jendela hitamnya untuk berhenti.

- **Suara speaker** (S): merekam suara yang keluar dari laptop, dari aplikasi apa pun. Mati = perangkat dilepas, tidak ada yang direkam.
- **Mikrofonmu** (M): merekam jawabanmu.
- **Bantu aku** (B), **Beri pertanyaan**, **Nilai latihan**: lewat AI di 9router (alamat dan kunci dibaca dari konfigurasi OpenCode).

Suara diproses di laptop dan tidak disimpan. Yang dikirim ke AI hanya teks transkrip dan CV. CV disimpan di `profil.json`.
Setelah ganti headphone, matikan lalu nyalakan lagi tombolnya. Folder `models` harus tetap satu folder dengan exe.

## Membangun dari kode sumber

Model suara tidak ikut di repo. Unduh dua berkas ini ke folder `models`:

- https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin
- https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin

Lalu: `cargo build --release` (butuh toolchain Rust `x86_64-pc-windows-gnu`, g++, cmake, ninja), lalu salin exe dari `target/release`.
Kalau muncul "os error 32" (berkas dikunci antivirus), ulangi atau pakai `CARGO_TARGET_DIR` di folder lain.
