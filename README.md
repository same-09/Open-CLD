# OpenCLD

App Windows kecil (Rust + UI HTML/CSS/JS). Jalan di tray.

Untuk tiap profile browser yang dipilih:
1. Buka browser di profile itu, tab ke `https://claude.ai/new`.
2. Ketik `hi`, tekan Enter.
3. Cek URL jadi `/chat/...` (artinya terkirim). Belum? Enter lagi, sampai batas coba.
4. Terkirim, maka tutup tab (atau window). Lanjut profile berikutnya.

Profile belum login ke Claude (diarahkan ke halaman login) langsung ditutup dan dilewati. Bisa dimatikan di Pengaturan > Perilaku. Gagal kirim, browser TIDAK ditutup.

## Build di GitHub

1. Buat repo, upload semua isi folder ini.
2. Push ke branch `main`. Tab **Actions** jalan otomatis (atau klik "Run workflow").
3. Selesai, buka run itu, unduh artifact **opencld-windows** (berisi `opencld.exe`).

Mau rilis: `git tag v0.1.0 && git push --tags` — `opencld.exe` masuk ke GitHub Releases.

## Build lokal (Windows)

```
cargo build --release
```
Hasil: `target\release\opencld.exe`. Butuh Rust + WebView2 (sudah ada di Windows 10/11).

## Aturan buka dan tutup tab

- Claude selalu dibuka di **window baru sendiri** (`--new-window`). Tab sisa sesi lama tetap di window lama dan tidak disentuh.
- Setelah terkirim: `Ctrl+W` di window itu. Karena isinya cuma tab Claude, window ikut tertutup.
- Kalau setelah browser dibuka tab aktif ternyata bukan Claude (window sesi lama di depan): app buka window baru (`Ctrl+N`) ke claude new, lalu kirim dan tutup window itu.
- Ada tab Claude lama (chat lama): URL tab itu diganti ke claude new. Kalau browser sudah terbuka dari awal, tab itu dibiarkan setelah terkirim.
- Belum login (`/login`, `/logout`, `/magic-link`, `/restricted`): window/tab Claude ditutup, profile dilewati.
- Kalau halaman Claude tetap tidak muncul: profile dilewati, tidak ada yang ditutup.

## Satu instance

OpenCLD hanya jalan satu kali. Membuka lagi (shortcut, exe, atau klik dua kali) cuma memunculkan jendela yang sudah jalan. Dipakai port lokal `127.0.0.1:47613` sebagai kunci.

## Update di dalam app

Pengaturan > **Pembaruan** > Cek pembaruan > Unduh dan pasang. App mengambil rilis terbaru dari GitHub Releases (`opencld.exe`), menggantinya, lalu jalan ulang sendiri. Tidak perlu buka browser.

- Butuh rilis dengan tag `v*` (lihat Build di GitHub) dan nomor versi di `Cargo.toml` yang lebih tinggi dari yang terpasang.
- Nama repo ditanam saat build dari `github.repository`. Build di komputer sendiri (tanpa env `OPENCLD_REPO`) tidak punya update otomatis.
- Repo harus publik. Exe lama disimpan sebagai `opencld.exe.old`.
- Tidak bisa update saat proses kirim sedang jalan.

## Pasang (setup)

Jalankan `OpenCLD-Setup.exe` (atau `opencld.exe` dari mana saja). Kalau belum terpasang, muncul wizard setup (UI HTML/CSS di `ui/setup.*`):

- Salin app ke `%LOCALAPPDATA%\Programs\OpenCLD`.
- Shortcut **Desktop** dan **Start Menu** (bisa dimatikan satu-satu).
- Daftar di **Pengaturan > Apps**, jadi bisa dihapus dari sana (`opencld.exe --uninstall`).
- Opsi **Mulai bersama Windows** dan **Buka setelah selesai**.
- Tombol **Jalankan tanpa pasang** = mode portable (`opencld.exe --portable`).

Pasang ulang di atas versi lama aman (file lama diganti nama jadi `opencld.exe.old`). Tutup OpenCLD yang jalan dulu kalau bisa. Hapus instalasi tidak menghapus pengaturan di `%APPDATA%\opencld`.

`opencld.exe --setup` memaksa wizard tampil walau sudah terpasang.

## Pakai

- Buka exe. Jendela muncul + ikon di tray (cincin gelap di kotak abu terang).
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

## Tampilan

UI mengikuti gaya Liner (lihat `docs/DESIGN.md` di repo Liner): warna netral, isi transparan (`fill`), dialog kaca (glass), radius 8/12/20, gerak pelan. Tema terang/gelap ikut sistem Windows.

## Font

UI memakai Inter (SIL Open Font License 1.1), ditanam di `ui/fonts.css` jadi tampil sama di semua PC tanpa perlu install font. Tekan `Ctrl+K` untuk command palette, `1`-`4` untuk pindah halaman.
