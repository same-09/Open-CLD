use crate::config::Config;
use crate::profiles::{self, Profile};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use serde_json::{json, Value};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Kirim pesan ke UI (JSON).
pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;

fn log(emit: &Emit, level: &str, text: impl Into<String>) {
    emit(json!({ "type": "log", "level": level, "text": text.into() }));
}

fn status(emit: &Emit, dir: &str, st: &str, note: &str) {
    emit(json!({ "type": "profile_status", "dir": dir, "status": st, "note": note }));
}

/// Tidur, tapi bisa dibatalkan. Return true kalau dibatalkan.
fn sleep_cancel(secs: u64, cancel: &AtomicBool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    cancel.load(Ordering::Relaxed)
}

fn pause_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn ctrl() -> Key {
    if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    }
}

fn combo(e: &mut Enigo, mods: &[Key], key: Key) -> Result<(), String> {
    let err = |x: enigo::InputError| x.to_string();
    for m in mods {
        e.key(*m, Direction::Press).map_err(err)?;
    }
    let r = e.key(key, Direction::Click).map_err(err);
    for m in mods.iter().rev() {
        let _ = e.key(*m, Direction::Release);
    }
    r
}

/// Ambil URL tab aktif: Ctrl+L, Ctrl+C, baca clipboard.
fn current_url(e: &mut Enigo, clip: &mut arboard::Clipboard) -> Result<String, String> {
    let _ = clip.set_text("");
    combo(e, &[ctrl()], Key::Unicode('l'))?;
    pause_ms(300);
    combo(e, &[ctrl()], Key::Unicode('c'))?;
    pause_ms(300);
    let url = clip.get_text().unwrap_or_default();
    // Esc dua kali: tutup address bar, fokus balik ke halaman
    e.key(Key::Escape, Direction::Click).map_err(|x| x.to_string())?;
    e.key(Key::Escape, Direction::Click).map_err(|x| x.to_string())?;
    Ok(url)
}

/// Jenis halaman di tab aktif.
#[derive(PartialEq, Clone, Copy)]
enum Page {
    /// halaman login Claude (belum login)
    Login,
    /// halaman Claude lain (new, recents, projects, ...)
    Claude,
    /// chat Claude yang sudah ada (/chat/...)
    Chat,
    /// New Tab kosong (sisa sesi / halaman awal browser)
    NewTab,
    /// bukan Claude (tab lain, jangan disentuh)
    Other,
    /// gagal baca URL
    Unknown,
}

fn classify(url: &str) -> Page {
    let u = url.trim().to_lowercase();
    if u.is_empty() {
        return Page::Unknown;
    }
    if u.starts_with("chrome://newtab")
        || u.starts_with("chrome://new-tab-page")
        || u.starts_with("edge://newtab")
        || u.starts_with("brave://newtab")
        || u.starts_with("about:blank")
    {
        return Page::NewTab;
    }
    if !u.contains("claude.ai") {
        return Page::Other;
    }
    if u.contains("/login")
        || u.contains("/logout")
        || u.contains("/magic-link")
        || u.contains("/restricted")
    {
        Page::Login
    } else if u.contains("/chat/") {
        Page::Chat
    } else {
        Page::Claude
    }
}

/// Tab Claude yang bukan "claude new" (mis. sisa sesi lama) perlu diarahkan ke URL awal.
fn needs_nav(url: &str) -> bool {
    let u = url.trim().to_lowercase();
    u.contains("claude.ai") && !u.contains("/new")
}

/// Ganti URL tab aktif: Ctrl+L, ketik URL, Enter.
fn navigate(e: &mut Enigo, url: &str) -> Result<(), String> {
    let err = |x: enigo::InputError| x.to_string();
    combo(e, &[ctrl()], Key::Unicode('l'))?;
    pause_ms(300);
    e.text(url).map_err(err)?;
    pause_ms(200);
    // buang saran auto-complete di address bar sebelum Enter
    e.key(Key::Delete, Direction::Click).map_err(err)?;
    e.key(Key::Return, Direction::Click).map_err(err)?;
    Ok(())
}

/// Browser ini sudah jalan sebelum kita buka profile? (cek nama proses)
fn browser_running(exe: &std::path::Path) -> bool {
    let name = match exe.file_name().and_then(|n| n.to_str()) {
        Some(n) => n.to_string(),
        None => return false,
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let filter = format!("IMAGENAME eq {name}");
        match Command::new("tasklist")
            .args(["/FI", filter.as_str(), "/NH"])
            .creation_flags(NO_WINDOW)
            .output()
        {
            Ok(o) => String::from_utf8_lossy(&o.stdout)
                .to_lowercase()
                .contains(&name.to_lowercase()),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let base = name.trim_end_matches(".exe").to_string();
        Command::new("pgrep")
            .args(["-x", base.as_str()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Tutup tab aktif (Ctrl+W). Claude dibuka di window sendiri (--new-window / Ctrl+N), jadi tab ini
/// satu-satunya di window itu dan window ikut tertutup. Window sesi lama tidak tersentuh.
fn close_tab(e: &mut Enigo) -> Result<(), String> {
    combo(e, &[ctrl()], Key::Unicode('w'))
}

/// Belum login: tutup tab Claude. Kalau fitur dimatikan, ikut pengaturan tutup biasa.
fn close_logged_out(e: &mut Enigo, cfg: &Config) -> Result<(), String> {
    if cfg.close_logged_out || cfg.close_mode != "none" {
        close_tab(e)
    } else {
        Ok(())
    }
}

/// Setelah pesan terkirim.
fn close_after_send(
    e: &mut Enigo,
    cfg: &Config,
    was_running: bool,
    reused: bool,
    emit: &Emit,
    p: &Profile,
) -> Result<(), String> {
    if cfg.close_mode == "none" {
        return Ok(());
    }
    if was_running && reused {
        // browser sudah terbuka dari awal dan tab Claude-nya milik user: biarkan
        log(
            emit,
            "info",
            format!("{}: browser sudah terbuka dan tab Claude lama dipakai, dibiarkan", label(p)),
        );
        return Ok(());
    }
    close_tab(e)
}

#[derive(PartialEq)]
enum Outcome {
    Sent,
    NotLoggedIn,
    Failed,
    Cancelled,
}

fn do_profile(
    cfg: &Config,
    exe: &std::path::Path,
    p: &Profile,
    e: &mut Enigo,
    clip: &mut arboard::Clipboard,
    emit: &Emit,
    cancel: &AtomicBool,
) -> Result<Outcome, String> {
    // browser sudah terbuka dari awal? (menentukan apakah tab lama boleh ditutup)
    let was_running = browser_running(exe);
    status(emit, &p.dir, "running", "membuka browser");
    Command::new(exe)
        .arg(format!("--profile-directory={}", p.dir))
        .arg("--new-window") // Claude di window sendiri: window sesi lama tidak ikut tertutup
        .arg(&cfg.url)
        .spawn()
        .map_err(|x| format!("gagal buka browser: {x}"))?;

    // Cek halaman berkali-kali selama load
    let mut started = Instant::now();
    let mut reused = false; // true = tab Claude lama dipakai ulang (bukan tab baru kita)
    let mut navigated = false;
    let mut opened_tab = false; // true = kita buka window baru sendiri karena tab aktif bukan Claude
    let mut page = Page::Unknown;
    if sleep_cancel(cfg.load_wait.min(2), cancel) {
        return Ok(Outcome::Cancelled);
    }
    loop {
        let url = current_url(e, clip)?;
        page = classify(&url);
        match page {
            // belum login: langsung tutup tab Claude
            Page::Login => {
                status(emit, &p.dir, "skip", "belum login ke Claude");
                log(
                    emit,
                    "warn",
                    format!("{}: belum login ke Claude (URL: {}), tab ditutup", label(p), url.trim()),
                );
                pause_ms(300);
                close_logged_out(e, cfg)?;
                return Ok(Outcome::NotLoggedIn);
            }
            // sudah ada tab Claude (sisa sesi / chat lama): ganti URL-nya ke claude new
            Page::Claude | Page::Chat if needs_nav(&url) && !navigated => {
                navigated = true;
                reused = true;
                status(emit, &p.dir, "running", "ganti tab Claude lama ke claude new");
                log(
                    emit,
                    "info",
                    format!("{}: tab Claude lama ditemukan, URL diganti ke {}", label(p), cfg.url),
                );
                navigate(e, &cfg.url)?;
                started = Instant::now();
                if sleep_cancel(1, cancel) {
                    return Ok(Outcome::Cancelled);
                }
                continue;
            }
            _ => {}
        }
        if started.elapsed() >= Duration::from_secs(cfg.load_wait) {
            // Tab aktif bukan Claude (mis. tab sisa sesi: New Tab, Wispbyte, dll).
            // Jangan pakai tab itu: buka window baru milik kita ke claude new.
            if matches!(page, Page::Other | Page::NewTab) && !opened_tab {
                opened_tab = true;
                status(emit, &p.dir, "running", "buka window Claude baru");
                log(
                    emit,
                    "info",
                    format!(
                        "{}: tab aktif bukan Claude (sisa sesi), buka window baru ke {}",
                        label(p),
                        cfg.url
                    ),
                );
                combo(e, &[ctrl()], Key::Unicode('n'))?;
                pause_ms(700);
                navigate(e, &cfg.url)?;
                started = Instant::now();
                if sleep_cancel(1, cancel) {
                    return Ok(Outcome::Cancelled);
                }
                continue;
            }
            break;
        }
        if sleep_cancel(1, cancel) {
            return Ok(Outcome::Cancelled);
        }
    }

    // Masih bukan Claude walau sudah buka tab baru: jangan ketik apa-apa dan jangan tutup apa-apa
    if matches!(page, Page::Other | Page::NewTab) {
        log(
            emit,
            "error",
            format!("{}: halaman Claude tidak muncul, dilewati (tidak ada yang ditutup)", label(p)),
        );
        return Ok(Outcome::Failed);
    }

    // Ketik pesan SEKALI supaya tidak jadi "hihi"
    status(emit, &p.dir, "running", "mengetik pesan");
    e.text(&cfg.message).map_err(|x| x.to_string())?;
    pause_ms(500);

    for i in 1..=cfg.max_tries {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Outcome::Cancelled);
        }
        status(
            emit,
            &p.dir,
            "running",
            &format!("kirim, cek {i}/{}", cfg.max_tries),
        );
        e.key(Key::Return, Direction::Click)
            .map_err(|x| x.to_string())?;
        if sleep_cancel(cfg.check_gap, cancel) {
            return Ok(Outcome::Cancelled);
        }
        let url = current_url(e, clip)?;
        match classify(&url) {
            Page::Login => {
                status(emit, &p.dir, "skip", "belum login ke Claude");
                log(emit, "warn", format!("{}: diarahkan ke login, tab ditutup", label(p)));
                pause_ms(300);
                close_logged_out(e, cfg)?;
                return Ok(Outcome::NotLoggedIn);
            }
            // chat sudah jadi = pesan terkirim
            Page::Chat => {
                if sleep_cancel(cfg.save_wait, cancel) {
                    return Ok(Outcome::Cancelled);
                }
                close_after_send(e, cfg, was_running, reused, emit, p)?;
                return Ok(Outcome::Sent);
            }
            _ => {}
        }
    }
    Ok(Outcome::Failed)
}

fn label(p: &Profile) -> String {
    if p.email.is_empty() {
        p.name.clone()
    } else {
        format!("{} ({})", p.name, p.email)
    }
}

/// Jalankan semua profile terpilih satu per satu.
pub fn run(cfg: Config, cancel: Arc<AtomicBool>, emit: Emit) {
    let finish = |emit: &Emit, ok: u32, skip: u32, fail: u32, stopped: bool| {
        emit(json!({
            "type": "done",
            "ok": ok, "skip": skip, "fail": fail, "stopped": stopped
        }));
    };

    let all = match profiles::scan(&cfg.browser) {
        Ok(l) => l,
        Err(err) => {
            log(&emit, "error", err);
            finish(&emit, 0, 0, 0, false);
            return;
        }
    };
    let list: Vec<Profile> = all
        .into_iter()
        .filter(|p| cfg.selected.contains(&p.dir))
        .collect();
    if list.is_empty() {
        log(&emit, "warn", "Tidak ada profile terpilih.");
        finish(&emit, 0, 0, 0, false);
        return;
    }

    let exe = match profiles::browser_exe(&cfg.browser) {
        Some(p) => p,
        None => {
            log(&emit, "error", "File browser tidak ketemu.");
            finish(&emit, 0, 0, 0, false);
            return;
        }
    };

    let mut enigo = match Enigo::new(&Settings::default()) {
        Ok(e) => e,
        Err(err) => {
            log(&emit, "error", format!("keyboard gagal siap: {err}"));
            finish(&emit, 0, 0, 0, false);
            return;
        }
    };
    let mut clip = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(err) => {
            log(&emit, "error", format!("clipboard gagal siap: {err}"));
            finish(&emit, 0, 0, 0, false);
            return;
        }
    };
    // simpan clipboard asli, balikin di akhir
    let saved_clip = clip.get_text().ok();

    for p in &list {
        status(&emit, &p.dir, "pending", "");
    }

    let (mut ok, mut skip, mut fail) = (0u32, 0u32, 0u32);
    let mut stopped = false;
    let total = list.len();

    for (idx, p) in list.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            stopped = true;
            break;
        }
        emit(json!({ "type": "progress", "index": idx, "total": total }));
        log(&emit, "info", format!("[{}/{}] {}", idx + 1, total, label(p)));

        match do_profile(&cfg, &exe, p, &mut enigo, &mut clip, &emit, &cancel) {
            Ok(Outcome::Sent) => {
                ok += 1;
                status(&emit, &p.dir, "ok", "terkirim");
                log(&emit, "ok", format!("{}: terkirim", label(p)));
            }
            Ok(Outcome::NotLoggedIn) => skip += 1,
            Ok(Outcome::Failed) => {
                fail += 1;
                status(&emit, &p.dir, "fail", "gagal kirim");
                log(
                    &emit,
                    "error",
                    format!("{}: gagal kirim. Browser TIDAK ditutup.", label(p)),
                );
            }
            Ok(Outcome::Cancelled) => {
                status(&emit, &p.dir, "pending", "dibatalkan");
                stopped = true;
                break;
            }
            Err(err) => {
                fail += 1;
                status(&emit, &p.dir, "fail", &err);
                log(&emit, "error", format!("{}: {err}", label(p)));
            }
        }

        if idx + 1 < total && sleep_cancel(cfg.gap_between, &cancel) {
            stopped = true;
            break;
        }
    }

    if let Some(t) = saved_clip {
        let _ = clip.set_text(t);
    }
    emit(json!({ "type": "progress", "index": total, "total": total }));
    finish(&emit, ok, skip, fail, stopped);
}
