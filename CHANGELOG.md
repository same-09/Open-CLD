# Changelog

## 0.1.5

- **Notifikasi update berisi catatan versi.** Saat ada versi baru, muncul notifikasi kaca di pojok kanan bawah berisi apa yang baru, dengan tombol "Lihat dan pasang" atau "Nanti". Muncul sekali per versi. Catatan yang sama tampil di Pengaturan > Pembaruan.
- Catatan rilis di GitHub Releases sekarang diambil dari `CHANGELOG.md`. Kalau isi Release kosong atau cuma nama versi, app mengambil catatannya langsung dari `CHANGELOG.md` di repo.

## 0.1.4

- **Satu instance saja.** OpenCLD tidak bisa dibuka dua kali. Kalau dibuka lagi, jendela yang sudah jalan langsung tampil. Start otomatis di tray tidak memunculkan jendela.
- **Update di dalam app, tanpa buka browser.** Pengaturan > Pembaruan: cek rilis GitHub, unduh dengan progres, ganti exe, jalan ulang sendiri. Cek otomatis diam-diam 3 detik setelah app dibuka. Titik merah muncul di menu Pengaturan kalau ada versi baru.
- Workflow menanam nama repo (`OPENCLD_REPO`) ke exe, jadi tidak perlu diatur manual.

## 0.1.3

### Tampilan (gaya Liner)
- UI dibuat ulang mengikuti Liner: warna netral, panel `fill` transparan, radius 8/12/20, gerak pelan. Tema terang/gelap ikut Windows.
- Top bar custom: jendela tanpa bingkai bawaan, strip tarik 50px, pil kaca minimize / maximize / tutup ke tray.
- Daftar profile, pengaturan (per bagian), saklar, tombol, dan Ctrl+K (kaca) disamakan dengan Liner.

### Setup / installer
- `opencld.exe` bisa memasang dirinya sendiri lewat wizard HTML/CSS: salin ke `%LOCALAPPDATA%\Programs\OpenCLD`, shortcut Desktop dan Start Menu, daftar di Apps Windows, opsi mulai bersama Windows.
- `--portable` jalan tanpa pasang, `--setup` paksa wizard, `--uninstall` hapus.
- Workflow ikut membuat `OpenCLD-Setup.exe`.

### Buka dan tutup tab
- Claude dibuka di window baru sendiri (`--new-window`). Setelah terkirim window itu tertutup, window dan tab sesi lama tetap.
- Tab sisa sesi (New Tab, tab lama) jadi tab aktif: app buka window baru (`Ctrl+N`) ke claude new.
- Ada tab Claude lama: URL-nya diganti ke claude new. Browser yang sudah terbuka dari awal: tab itu dibiarkan.
- Belum login (`/login`, `/logout`, `/magic-link`, `/restricted`): langsung ditutup, profile dilewati. Bisa dimatikan di Pengaturan.
- Mode lama "Tutup window" yang menutup semua tab dihapus.

### Perbaikan
- Tab aktif bukan Claude: dulu profile dilewati dan tab itu bisa ikut tertutup. Sekarang app buka window sendiri dan tidak menyentuh tab lain.
