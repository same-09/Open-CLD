//! Setup: exe ini bisa memasang dirinya sendiri.
//! Jalan dari luar folder pasang -> tampil wizard (HTML/CSS di ui/setup.*).
//! Wizard: salin exe, buat shortcut Desktop + Start Menu, daftar di "Apps" Windows.
//! `--setup` paksa tampil wizard, `--portable` lewati, `--uninstall` hapus.

use crate::{config, schedule};
use serde_json::{json, Value};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};

const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenCLD";

enum SetupEvent {
    /// pesan dari UI (JSON string)
    Ipc(String),
    /// pesan ke UI (JSON string)
    ToUi(String),
}

struct Options {
    desktop: bool,
    menu: bool,
    autostart: bool,
}

// ---------- lokasi ----------

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join("OpenCLD")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("opencld.exe")
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn is_installed_copy() -> bool {
    match std::env::current_exe() {
        Ok(me) => same_file(&me, &installed_exe()),
        Err(_) => false,
    }
}

/// Tampilkan wizard? Hanya di Windows, dan hanya kalau exe ini bukan salinan terpasang.
pub fn should_show(args: &[String]) -> bool {
    if !cfg!(windows) {
        return false;
    }
    if args.iter().any(|a| a == "--tray" || a == "--portable") {
        return false;
    }
    if args.iter().any(|a| a == "--setup") {
        return true;
    }
    !is_installed_copy()
}

// ---------- helper sistem ----------

/// Jalankan program tanpa jendela console. true kalau exit code 0.
fn run_hidden(program: &str, args: &[&str]) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn reg_add(name: &str, kind: &str, value: &str) -> bool {
    run_hidden(
        "reg",
        &["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", value, "/f"],
    )
}

/// escape tanda kutip tunggal untuk PowerShell
fn ps_q(s: &str) -> String {
    s.replace('\'', "''")
}

/// Buat atau hapus shortcut Desktop dan Start Menu (lewat WScript.Shell).
fn sync_shortcuts(exe: &Path, dir: &Path, ico: &Path, desktop: bool, menu: bool) -> bool {
    let flag = |b: bool| if b { "$true" } else { "$false" };
    let script = format!(
        "$ErrorActionPreference='Stop';\
         $ws=New-Object -ComObject WScript.Shell;\
         function Mk($folder,$want){{\
           $p=Join-Path $folder 'OpenCLD.lnk';\
           if($want){{\
             $s=$ws.CreateShortcut($p);\
             $s.TargetPath='{exe}';\
             $s.WorkingDirectory='{dir}';\
             $s.IconLocation='{ico}';\
             $s.Description='OpenCLD';\
             $s.Save()\
           }}elseif(Test-Path $p){{Remove-Item $p -Force}}\
         }};\
         Mk ([Environment]::GetFolderPath('Desktop')) {d};\
         Mk ([Environment]::GetFolderPath('Programs')) {m}",
        exe = ps_q(&exe.display().to_string()),
        dir = ps_q(&dir.display().to_string()),
        ico = ps_q(&ico.display().to_string()),
        d = flag(desktop),
        m = flag(menu),
    );
    run_hidden(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script.as_str(),
        ],
    )
}

/// Tulis ikon .ico (64x64, BMP 32 bit) dari ikon bawaan app, buat shortcut dan daftar Apps.
fn write_ico(path: &Path) -> std::io::Result<()> {
    let (rgba, w, h) = crate::icon_rgba();
    let pix = (w * h * 4) as usize;
    let mask = (((w + 31) / 32) * 4 * h) as usize;
    let mut b: Vec<u8> = Vec::with_capacity(22 + 40 + pix + mask);
    // ICONDIR
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY
    b.push(w as u8);
    b.push(h as u8);
    b.push(0);
    b.push(0);
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&((40 + pix + mask) as u32).to_le_bytes());
    b.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER (tinggi dua kali: gambar + mask)
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&((h * 2) as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&(pix as u32).to_le_bytes());
    b.extend_from_slice(&0i32.to_le_bytes());
    b.extend_from_slice(&0i32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // piksel BGRA, baris dari bawah
    for y in (0..h).rev() {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            b.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    b.extend(std::iter::repeat(0u8).take(mask));
    std::fs::write(path, b)
}

// ---------- pasang ----------

fn pause() {
    std::thread::sleep(Duration::from_millis(350));
}

fn do_install(o: &Options, emit: &dyn Fn(Value)) -> Result<(), String> {
    let step = |id: &str, st: &str| emit(json!({ "type": "step", "id": id, "state": st }));
    let warn = |text: &str| emit(json!({ "type": "warn", "text": text }));

    let dir = install_dir();
    let dst = installed_exe();
    let ico = dir.join("opencld.ico");

    // 1. salin file
    step("copy", "run");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder: {e}"))?;
    let src = std::env::current_exe().map_err(|e| format!("Gagal baca lokasi exe: {e}"))?;
    if !same_file(&src, &dst) {
        if dst.exists() {
            // exe lama mungkin masih jalan: boleh di-rename, tidak boleh ditimpa
            let old = dir.join("opencld.exe.old");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(&dst, &old);
        }
        std::fs::copy(&src, &dst).map_err(|e| {
            format!("Gagal menyalin file: {e}. Tutup OpenCLD yang sedang jalan lalu coba lagi.")
        })?;
    }
    let _ = write_ico(&ico);
    pause();
    step("copy", "ok");

    // 2. shortcut
    step("shortcut", "run");
    if !sync_shortcuts(&dst, &dir, &ico, o.desktop, o.menu) {
        warn("Shortcut gagal dibuat. App tetap terpasang, buka lewat folder pasang.");
    }
    pause();
    step("shortcut", "ok");

    // 3. daftar di Windows (Apps), mulai bersama Windows, simpan pengaturan
    step("register", "run");
    let uninstall = format!("\"{}\" --uninstall", dst.display());
    let ok = reg_add("DisplayName", "REG_SZ", "OpenCLD")
        & reg_add("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION"))
        & reg_add("Publisher", "REG_SZ", "OpenCLD")
        & reg_add("DisplayIcon", "REG_SZ", &ico.display().to_string())
        & reg_add("InstallLocation", "REG_SZ", &dir.display().to_string())
        & reg_add("UninstallString", "REG_SZ", &uninstall)
        & reg_add("NoModify", "REG_DWORD", "1")
        & reg_add("NoRepair", "REG_DWORD", "1");
    if !ok {
        warn("Gagal mendaftar di daftar Apps Windows. App tetap jalan.");
    }
    schedule::set_autostart_path(o.autostart, &dst);
    let mut cfg = config::load();
    cfg.autostart = o.autostart;
    let _ = config::save(&cfg);
    pause();
    step("register", "ok");
    Ok(())
}

/// Hapus: shortcut, daftar Apps, autostart, lalu folder pasang (setelah proses ini keluar).
/// Pengaturan di %APPDATA%\opencld dibiarkan.
pub fn uninstall() {
    let dir = install_dir();
    let ico = dir.join("opencld.ico");
    let _ = sync_shortcuts(&installed_exe(), &dir, &ico, false, false);
    let _ = run_hidden("reg", &["delete", UNINSTALL_KEY, "/f"]);
    schedule::set_autostart(false);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd")
            .raw_arg(format!(
                "/C ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{}\"",
                dir.display()
            ))
            .creation_flags(NO_WINDOW)
            .spawn();
    }
}

fn launch(exe: &Path, args: &[&str]) {
    let _ = Command::new(exe).args(args).spawn();
}

// ---------- jendela wizard ----------

fn build_html() -> String {
    let html = include_str!("../ui/setup.html");
    let fonts = include_str!("../ui/fonts.css");
    let css = format!(
        "{}\n{}",
        include_str!("../ui/style.css"),
        include_str!("../ui/setup.css")
    );
    let js = include_str!("../ui/setup.js");
    html.replace("/*__FONTS__*/", fonts)
        .replace("/*__CSS__*/", &css)
        .replace("//__JS__", js)
}

pub fn run_window() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoopBuilder::<SetupEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (rgba, w, h) = crate::icon_rgba();
    let win_icon = tao::window::Icon::from_rgba(rgba, w, h).ok();
    let window = WindowBuilder::new()
        .with_title("Pasang OpenCLD")
        .with_inner_size(LogicalSize::new(760.0, 620.0))
        .with_resizable(false)
        .with_decorations(false) // top bar dibuat sendiri di HTML (gaya Liner)
        .with_window_icon(win_icon)
        .build(&event_loop)?;

    let ipc_proxy = proxy.clone();
    let mut web_ctx = WebContext::new(Some(config::config_dir().join("webview-setup")));
    let builder = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_html(build_html())
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(SetupEvent::Ipc(req.body().clone()));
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

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _keep_alive = (&web_ctx, &window);

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,

            Event::UserEvent(SetupEvent::ToUi(json_str)) => {
                let _ = webview.evaluate_script(&format!(
                    "window.onBackend && window.onBackend({json_str})"
                ));
            }

            Event::UserEvent(SetupEvent::Ipc(body)) => {
                let msg: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                match msg["cmd"].as_str().unwrap_or("") {
                    "init" => {
                        let info = json!({
                            "type": "info",
                            "dir": install_dir().display().to_string(),
                            "update": installed_exe().exists(),
                            "version": env!("CARGO_PKG_VERSION"),
                        });
                        let _ = proxy.send_event(SetupEvent::ToUi(info.to_string()));
                    }
                    "install" => {
                        let flag = |k: &str| msg["opts"][k].as_bool().unwrap_or(false);
                        let opts = Options {
                            desktop: flag("desktop"),
                            menu: flag("menu"),
                            autostart: flag("autostart"),
                        };
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let emit = |v: Value| {
                                let _ = p.send_event(SetupEvent::ToUi(v.to_string()));
                            };
                            match do_install(&opts, &emit) {
                                Ok(()) => emit(json!({ "type": "done" })),
                                Err(text) => emit(json!({ "type": "error", "text": text })),
                            }
                        });
                    }
                    "launch" => {
                        launch(&installed_exe(), &[]);
                        *control_flow = ControlFlow::Exit;
                    }
                    "portable" => {
                        if let Ok(me) = std::env::current_exe() {
                            launch(&me, &["--portable"]);
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                    "close" => *control_flow = ControlFlow::Exit,
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "minimize" => window.set_minimized(true),
                    _ => {}
                }
            }

            _ => {}
        }
    })
}
