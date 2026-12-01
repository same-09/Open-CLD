# Changelog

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
- Ada tab Claude lama: URL-nya diganti ke claude new, lalu pesan dikirim.
- Belum login (diarahkan ke login): tab Claude langsung ditutup, profile dilewati. Bisa dimatikan di Pengaturan.
- Setelah terkirim hanya tab Claude yang ditutup. Window dan tab lain tidak pernah ditutup.
- Browser sudah terbuka dari awal dan tab Claude lama dipakai: tab dibiarkan.
- Mode "Tutup window" dihapus.

### Perbaikan
- Tab aktif bukan Claude: profile dilewati dan tab tidak disentuh (dulu bisa ikut tertutup).
