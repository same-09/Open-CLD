#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod automation;
mod config;
mod profiles;
mod schedule;
mod setup;
mod single;
mod update;

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebViewBuilder};

enum UserEvent {
    /// pesan dari UI (JSON string)
    Ipc(String),
    /// pesan ke UI (JSON string)
    ToUi(String),
    /// aksi dari tray: "show" | "run" | "stop" | "quit"
    Tray(&'static str),
    /// detak tiap 10 detik, buat cek jadwal
    Tick,
}

// ---------- ikon (cincin gelap di kotak abu terang, gaya Liner, dibuat lewat kode) ----------

pub(crate) fn icon_rgba() -> (Vec<u8>, u32, u32) {
    const N: u32 = 64;
    let mut px = vec![0u8; (N * N * 4) as usize];
    let radius = 14.0f32;
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // kotak membulat 2..62
            let (lo, hi) = (2.0f32, 62.0f32);
            let cx = fx.clamp(lo + radius, hi - radius);
            let cy = fy.clamp(lo + radius, hi - radius);
            let inside = (fx - cx).powi(2) + (fy - cy).powi(2) <= radius * radius
                && fx >= lo
                && fx <= hi
                && fy >= lo
                && fy <= hi;
            if !inside {
                continue;
            }
            let d = ((fx - 32.0).powi(2) + (fy - 32.0).powi(2)).sqrt();
            let white = (13.0..=20.0).contains(&d);
            let i = ((y * N + x) * 4) as usize;
            if white {
                px[i..i + 4].copy_from_slice(&[10, 10, 10, 255]);
            } else {
                px[i..i + 4].copy_from_slice(&[217, 217, 221, 255]);
            }
        }
    }
    (px, N, N)
}

// ---------- halaman UI (HTML + CSS + JS digabung jadi satu) ----------

fn build_html() -> String {
    let html = include_str!("../ui/index.html");
    let css = include_str!("../ui/style.css");
    let fonts = include_str!("../ui/fonts.css");
    let js = include_str!("../ui/app.js");
    html.replace("/*__FONTS__*/", fonts).replace("/*__CSS__*/", css).replace("//__JS__", js)
}

// ---------- state runner ----------

struct Runner {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

fn to_ui(proxy: &EventLoopProxy<UserEvent>, v: Value) {
    let _ = proxy.send_event(UserEvent::ToUi(v.to_string()));
}

fn send_profiles(proxy: &EventLoopProxy<UserEvent>, cfg: &mut config::Config) {
    match profiles::scan(&cfg.browser) {
        Ok(list) => {
            // pertama kali: pilih semua profile yang punya email
            if cfg.selected.is_empty() {
                cfg.selected = list
                    .iter()
                    .filter(|p| !p.email.is_empty())
                    .map(|p| p.dir.clone())
                    .collect();
            }
            to_ui(proxy, json!({ "type": "config", "config": cfg }));
            to_ui(proxy, json!({ "type": "profiles", "list": list }));
        }
        Err(err) => {
            to_ui(proxy, json!({ "type": "config", "config": cfg }));
            to_ui(proxy, json!({ "type": "profiles", "list": [], "error": err }));
        }
    }
}

fn start_run(proxy: &EventLoopProxy<UserEvent>, runner: &Runner, cfg: config::Config) -> bool {
    if runner.running.swap(true, Ordering::SeqCst) {
        return false;
    }
    runner.cancel.store(false, Ordering::SeqCst);
    let cancel = runner.cancel.clone();
    let running = runner.running.clone();
    let p = proxy.clone();
    to_ui(proxy, json!({ "type": "state", "running": true }));

    std::thread::spawn(move || {
        let p2 = p.clone();
        let emit: automation::Emit = Arc::new(move |v| to_ui(&p2, v));
        automation::run(cfg, cancel, emit);
        running.store(false, Ordering::SeqCst);
        to_ui(&p, json!({ "type": "state", "running": false }));
    });
    true
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    // hapus instalasi (dari daftar Apps Windows)
    if args.iter().any(|a| a == "--uninstall") {
        setup::uninstall();
        return Ok(());
    }
    // exe belum terpasang: tampil wizard setup (HTML/CSS)
    if setup::should_show(&args) {
        return setup::run_window();
    }
    let start_hidden = args.iter().any(|a| a == "--tray");
    let after_update = args.iter().any(|a| a == "--updated");

    // satu instance saja: kalau sudah ada yang jalan, minta dia tampil lalu keluar
    // (start otomatis di tray tidak memunculkan jendela yang lama)
    let single_guard = single::acquire(!start_hidden, after_update);
    if let single::Guard::Other = single_guard {
        return Ok(());
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // ----- window -----
    let (rgba, w, h) = icon_rgba();
    let win_icon = tao::window::Icon::from_rgba(rgba.clone(), w, h).ok();
    let window = WindowBuilder::new()
        .with_title("OpenCLD")
        .with_inner_size(LogicalSize::new(980.0, 720.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_decorations(false) // top bar dibuat sendiri di HTML (gaya Liner)
        .with_window_icon(win_icon)
        .with_visible(!start_hidden)
        .build(&event_loop)?;

    if let single::Guard::First(listener) = single_guard {
        let sp = proxy.clone();
        single::serve(listener, move || {
            let _ = sp.send_event(UserEvent::Tray("show"));
        });
    }

    // ----- webview -----
    let ipc_proxy = proxy.clone();
    let mut web_ctx = WebContext::new(Some(config::config_dir().join("webview")));
    let builder = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_html(build_html())
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().clone()));
        });

    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    ))]
    let webview = builder.build(&window)?;
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().ok_or("vbox tidak ada")?;
        builder.build_gtk(vbox)?
    };

    // ----- tray -----
    let menu = Menu::new();
    let m_show = MenuItem::with_id("show", "Buka jendela", true, None);
    let m_run = MenuItem::with_id("run", "Jalankan sekarang", true, None);
    let m_stop = MenuItem::with_id("stop", "Berhenti", true, None);
    let m_quit = MenuItem::with_id("quit", "Keluar", true, None);
    menu.append_items(&[
        &m_show,
        &m_run,
        &m_stop,
        &PredefinedMenuItem::separator(),
        &m_quit,
    ])?;

    let (trgba, tw, th) = icon_rgba();
    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("OpenCLD")
        .with_icon(tray_icon::Icon::from_rgba(trgba, tw, th)?)
        .build()?;

    let mp = proxy.clone();
    let _ = MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        let act = match e.id.0.as_str() {
            "show" => "show",
            "run" => "run",
            "stop" => "stop",
            "quit" => "quit",
            _ => return,
        };
        let _ = mp.send_event(UserEvent::Tray(act));
    })));
    let tp = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        let show = matches!(
            e,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } | TrayIconEvent::DoubleClick { .. }
        );
        if show {
            let _ = tp.send_event(UserEvent::Tray("show"));
        }
    }));

    // ----- detak jadwal -----
    let tick_proxy = proxy.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        if tick_proxy.send_event(UserEvent::Tick).is_err() {
            break;
        }
    });

    // ----- state -----
    let mut cfg = config::load();
    cfg.schedule_times = schedule::normalize(&cfg.schedule_times);
    let mut last_fired = String::new();
    let runner = Runner {
        cancel: Arc::new(AtomicBool::new(false)),
        running: Arc::new(AtomicBool::new(false)),
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _keep_alive = &web_ctx; // WebContext harus hidup selama app jalan

        match event {
            // tombol X = sembunyi ke tray, app tetap jalan
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                window.set_visible(false);
            }

            Event::UserEvent(UserEvent::ToUi(json_str)) => {
                // ringkasan di tooltip tray saat selesai
                if let Ok(v) = serde_json::from_str::<Value>(&json_str) {
                    if v["type"] == "done" {
                        let tip = format!(
                            "OpenCLD - selesai: {} terkirim, {} lewat, {} gagal",
                            v["ok"], v["skip"], v["fail"]
                        );
                        let _ = tray_icon.set_tooltip(Some(tip));
                    }
                }
                let _ = webview.evaluate_script(&format!(
                    "window.onBackend && window.onBackend({json_str})"
                ));
            }

            Event::UserEvent(UserEvent::Tick) => {
                if !cfg.schedule_enabled {
                    return;
                }
                if let Some(key) = schedule::due_key(&cfg.schedule_times) {
                    if key == last_fired {
                        return; // jadwal menit ini sudah jalan
                    }
                    last_fired = key;
                    let hm = last_fired.split(' ').nth(1).unwrap_or("").to_string();
                    if runner.running.load(Ordering::SeqCst) {
                        to_ui(
                            &proxy,
                            json!({ "type": "log", "level": "warn",
                                    "text": format!("Jadwal {hm}: dilewati, masih ada proses jalan.") }),
                        );
                        return;
                    }
                    to_ui(
                        &proxy,
                        json!({ "type": "log", "level": "info",
                                "text": format!("Jadwal {hm}: mulai.") }),
                    );
                    if cfg.hide_on_run {
                        window.set_visible(false);
                    }
                    start_run(&proxy, &runner, cfg.clone());
                }
            }

            Event::UserEvent(UserEvent::Tray(act)) => match act {
                "show" => {
                    window.set_visible(true);
                    window.set_focus();
                }
                "run" => {
                    if cfg.hide_on_run {
                        window.set_visible(false);
                    }
                    if !start_run(&proxy, &runner, cfg.clone()) {
                        // sudah jalan
                    }
                }
                "stop" => runner.cancel.store(true, Ordering::SeqCst),
                "quit" => {
                    runner.cancel.store(true, Ordering::SeqCst);
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },

            Event::UserEvent(UserEvent::Ipc(body)) => {
                let msg: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                let apply_cfg = |cfg: &mut config::Config, msg: &Value| {
                    if let Some(c) = msg.get("config") {
                        if let Ok(mut new) = serde_json::from_value::<config::Config>(c.clone()) {
                            new.schedule_times = schedule::normalize(&new.schedule_times);
                            if new.autostart != cfg.autostart {
                                schedule::set_autostart(new.autostart);
                            }
                            *cfg = new;
                            let _ = config::save(cfg);
                        }
                    }
                };
                match msg["cmd"].as_str().unwrap_or("") {
                    "init" => {
                        send_profiles(&proxy, &mut cfg);
                        to_ui(
                            &proxy,
                            json!({ "type": "update", "state": "idle",
                                    "current": env!("CARGO_PKG_VERSION"),
                                    "repo": update::repo().is_some() }),
                        );
                    }
                    "update_check" => {
                        let p = proxy.clone();
                        update::check_async(
                            move |v| to_ui(&p, v),
                            msg["silent"].as_bool().unwrap_or(false),
                        );
                    }
                    "update_install" => {
                        if runner.running.load(Ordering::SeqCst) {
                            to_ui(
                                &proxy,
                                json!({ "type": "update", "state": "error",
                                        "current": env!("CARGO_PKG_VERSION"),
                                        "text": "Tunggu proses kirim selesai dulu." }),
                            );
                        } else {
                            let p = proxy.clone();
                            let q = proxy.clone();
                            update::install_async(move |v| to_ui(&p, v), move || {
                                let _ = q.send_event(UserEvent::Tray("quit"));
                            });
                        }
                    }
                    "scan" => {
                        apply_cfg(&mut cfg, &msg);
                        send_profiles(&proxy, &mut cfg);
                    }
                    "save" => apply_cfg(&mut cfg, &msg),
                    "start" => {
                        apply_cfg(&mut cfg, &msg);
                        if cfg.hide_on_run {
                            window.set_visible(false);
                        }
                        start_run(&proxy, &runner, cfg.clone());
                    }
                    "stop" => runner.cancel.store(true, Ordering::SeqCst),
                    "hide" => window.set_visible(false),
                    // top bar custom: tarik, minimize, maximize
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "minimize" => window.set_minimized(true),
                    "maximize" => window.set_maximized(!window.is_maximized()),
                    "quit" => {
                        runner.cancel.store(true, Ordering::SeqCst);
                        *control_flow = ControlFlow::Exit;
                    }
                    _ => {}
                }
            }

            _ => {}
        }
    });
}
