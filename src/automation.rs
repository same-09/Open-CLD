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

/// URL tanda belum login: halaman login, logout, atau keluar dari claude.ai
fn is_logged_out(url: &str) -> bool {
    let u = url.trim().to_lowercase();
    if u.is_empty() {
        return false; // gagal baca URL, jangan asal tutup
    }
    u.contains("/login")
        || u.contains("/logout")
        || u.contains("/magic-link")
        || u.contains("accounts.google.com")
        || !u.contains("claude.ai")
}

/// Tutup browser karena belum login. Kalau mode tutup = "none", tetap tutup tab.
fn close_logged_out(e: &mut Enigo, cfg: &Config) -> Result<(), String> {
    if !cfg.close_logged_out {
        return close_tab(e, &cfg.close_mode);
    }
    let mode = if cfg.close_mode == "none" { "tab" } else { cfg.close_mode.as_str() };
    close_tab(e, mode)
}

fn close_tab(e: &mut Enigo, mode: &str) -> Result<(), String> {
    match mode {
        "window" => combo(e, &[ctrl(), Key::Shift], Key::Unicode('w')),
        "none" => Ok(()),
        _ => combo(e, &[ctrl()], Key::Unicode('w')),
    }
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
    status(emit, &p.dir, "running", "membuka browser");
    Command::new(exe)
        .arg(format!("--profile-directory={}", p.dir))
        .arg(&cfg.url)
        .spawn()
        .map_err(|x| format!("gagal buka browser: {x}"))?;

    // Cek halaman berkali-kali selama load: kalau diarahkan ke login, langsung tutup
    let started = Instant::now();
    let first = cfg.load_wait.min(2);
    if sleep_cancel(first, cancel) {
        return Ok(Outcome::Cancelled);
    }
    loop {
        let url = current_url(e, clip)?;
        if is_logged_out(&url) {
            status(emit, &p.dir, "skip", "belum login ke Claude");
            log(
                emit,
                "warn",
                format!("{}: belum login ke Claude (URL: {}), browser ditutup", label(p), url.trim()),
            );
            pause_ms(300);
            close_logged_out(e, cfg)?;
            return Ok(Outcome::NotLoggedIn);
        }
        if started.elapsed() >= Duration::from_secs(cfg.load_wait) {
            break;
        }
        if sleep_cancel(1, cancel) {
            return Ok(Outcome::Cancelled);
        }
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
        if is_logged_out(&url) {
            status(emit, &p.dir, "skip", "belum login ke Claude");
            log(emit, "warn", format!("{}: diarahkan ke login, browser ditutup", label(p)));
            pause_ms(300);
            close_logged_out(e, cfg)?;
            return Ok(Outcome::NotLoggedIn);
        }
        if url.contains("/chat/") {
            // chat sudah jadi = pesan terkirim
            if sleep_cancel(cfg.save_wait, cancel) {
                return Ok(Outcome::Cancelled);
            }
            close_tab(e, &cfg.close_mode)?;
            return Ok(Outcome::Sent);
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
                log(&emit, "ok", format!("{}: terkirim, browser ditutup", label(p)));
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
