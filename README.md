# OpenCLD

App Windows kecil (Rust + UI HTML/CSS/JS). Jalan di tray.

Untuk tiap profile browser yang dipilih:
1. Buka browser di profile itu, tab ke `https://claude.ai/new`.
2. Ketik `hi`, tekan Enter.
3. Cek URL jadi `/chat/...` (artinya terkirim). Belum? Enter lagi, sampai batas coba.
4. Terkirim, maka tutup tab (atau window). Lanjut profile berikutnya.

Profile belum login ke Claude akan dilewati. Gagal kirim, browser TIDAK ditutup.

## Build di GitHub

1. Buat repo, upload semua isi folder ini.
2. Push ke branch `main`. Tab **Actions** jalan otomatis (atau klik "Run workflow").
3. Selesai, buka run itu, unduh artifact **opencld-windows**.

Mau rilis: `git tag v0.1.0 && git push --tags` — zip masuk ke GitHub Releases.

## Build lokal (Windows)

```
cargo build --release
```
Hasil: `target\release\opencld.exe`. Butuh Rust + WebView2 (sudah ada di Windows 10/11).

## Pakai

- Buka exe. Jendela muncul + ikon di tray (cincin putih di kotak indigo).
- Pilih browser (Chrome/Edge/Brave), centang profile, tekan **Mulai**.
- Tombol X = sembunyi ke tray, app tetap jalan di background.
- Klik kiri ikon tray = buka jendela. Klik kanan = menu (Jalankan, Berhenti, Keluar).
- `opencld.exe --tray` = mulai langsung tersembunyi di tray.

## Jadwal

- Kartu **Jadwal**: nyalakan saklar, atur jam (mis. 06:00 dan 18:00), tambah atau hapus jam.
- Pada jam itu app jalan sendiri untuk semua profile terpilih (jendela disembunyikan dulu).
- App harus hidup di tray, PC menyala dan tidak terkunci. Jam terlewat saat app mati tidak dikejar.
- **Mulai bersama Windows**: app start otomatis ke tray saat login (lewat registry HKCU Run).

Pengaturan tersimpan di `%APPDATA%\opencld\config.json`.

## Penting

- App mengontrol **keyboard** (Ctrl+L, Ctrl+C, Enter, Ctrl+W). Saat jalan, jangan klik atau ketik di window lain.
- Clipboard dipakai sebentar buat baca URL, lalu dikembalikan.
- Jendela app disembunyikan saat jalan supaya browser di depan (bisa dimatikan di pengaturan).
- Setiap profile harus sudah login ke claude.ai.

## Font

UI memakai Inter (SIL Open Font License 1.1), ditanam di `ui/fonts.css` jadi tampil sama di semua PC tanpa perlu install font. Tekan `Ctrl+K` untuk command palette, `1`-`4` untuk pindah halaman.
