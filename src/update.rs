//! Update dari dalam app, tanpa buka browser.
//! Cek rilis terbaru di GitHub Releases, unduh exe-nya, ganti exe yang sedang jalan, lalu jalan ulang.
//! Pakai curl.exe (bawaan Windows 10+) atau PowerShell, jadi tidak perlu library tambahan.
//! Nama repo diambil saat build dari env OPENCLD_REPO (diisi otomatis oleh GitHub Actions).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// "pemilik/nama-repo" yang ditanam saat build, kalau ada.
pub fn repo() -> Option<&'static str> {
    option_env!("OPENCLD_REPO").filter(|r| r.contains('/'))
}

fn cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // tanpa jendela console
    }
    c
}

fn curl_name() -> &'static str {
    if cfg!(windows) {
        "curl.exe"
    } else {
        "curl"
    }
}

fn http_get(url: &str) -> Result<String, String> {
    let out = cmd(curl_name())
        .args([
            "-sSL",
            "--max-time",
            "20",
            "-H",
            "User-Agent: opencld",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
        }
    }
    if cfg!(windows) {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;\
             (Invoke-WebRequest -UseBasicParsing -Headers @{{'User-Agent'='opencld'}} -Uri '{}').Content",
            url.replace('\'', "''")
        );
        if let Ok(o) = cmd("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script.as_str()])
            .output()
        {
            if o.status.success() {
                return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
            }
        }
    }
    Err("Tidak bisa terhubung ke GitHub. Cek koneksi internet.".into())
}

/// Ambil bagian "## <versi>" dari teks CHANGELOG (markdown).
fn extract_section(md: &str, ver: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    let mut on = false;
    for l in md.lines() {
        if let Some(rest) = l.strip_prefix("## ") {
            if on {
                break;
            }
            if rest.trim() == ver {
                on = true;
            }
            continue;
        }
        if on {
            out.push(l);
        }
    }
    let t = out.join("\n").trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

/// Catatan versi `tag` langsung dari CHANGELOG.md di repo (dipakai kalau isi Release kosong/singkat).
fn changelog_notes(repo: &str, tag: &str) -> Option<String> {
    let url = format!("https://raw.githubusercontent.com/{repo}/{tag}/CHANGELOG.md");
    let body = http_get(&url).ok()?;
    extract_section(&body, tag.trim_start_matches(|c: char| c == 'v' || c == 'V'))
}

struct Release {
    tag: String,
    notes: String,
    asset_url: String,
    size: u64,
}

fn latest_release(repo: &str) -> Result<Release, String> {
    let body = http_get(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
    let v: Value = serde_json::from_str(&body).map_err(|_| "Jawaban GitHub tidak terbaca.".to_string())?;
    let tag = match v["tag_name"].as_str() {
        Some(t) => t.to_string(),
        None => return Err("Belum ada rilis di GitHub.".into()),
    };
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let pick = |want: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str().map(|n| n.eq_ignore_ascii_case(want)).unwrap_or(false))
    };
    let asset = pick("opencld.exe")
        .or_else(|| pick("OpenCLD-Setup.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|a| a["name"].as_str().map(|n| n.to_lowercase().ends_with(".exe")).unwrap_or(false))
        })
        .ok_or_else(|| "Rilis ini tidak punya file .exe.".to_string())?;
    let mut notes = v["body"].as_str().unwrap_or("").trim().to_string();
    if notes.chars().count() < 25 {
        // Release lama cuma berisi nama versi: ambil dari CHANGELOG.md
        if let Some(n) = changelog_notes(repo, &tag) {
            notes = n;
        }
    }
    Ok(Release {
        tag,
        notes,
        asset_url: asset["browser_download_url"].as_str().unwrap_or("").to_string(),
        size: asset["size"].as_u64().unwrap_or(0),
    })
}

fn ver(s: &str) -> Vec<u64> {
    s.trim()
        .trim_start_matches(|c: char| c == 'v' || c == 'V')
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    ver(latest) > ver(current)
}

/// Cek rilis terbaru (di thread). `silent` = jangan lapor kalau sudah terbaru atau gagal.
pub fn check_async<F>(emit: F, silent: bool)
where
    F: Fn(Value) + Send + 'static,
{
    std::thread::spawn(move || {
        let current = env!("CARGO_PKG_VERSION");
        let repo = match repo() {
            Some(r) => r,
            None => {
                if !silent {
                    emit(json!({ "type": "update", "state": "norepo", "current": current }));
                }
                return;
            }
        };
        if !silent {
            emit(json!({ "type": "update", "state": "checking", "current": current }));
        }
        match latest_release(repo) {
            Ok(r) if is_newer(&r.tag, current) => emit(json!({
                "type": "update", "state": "available", "current": current,
                "latest": r.tag.trim_start_matches('v'), "notes": r.notes, "size": r.size,
            })),
            Ok(_) => {
                if !silent {
                    emit(json!({ "type": "update", "state": "latest", "current": current }));
                }
            }
            Err(e) => {
                if !silent {
                    emit(json!({ "type": "update", "state": "error", "current": current, "text": e }));
                }
            }
        }
    });
}

fn ps_download(url: &str, dest: &Path) -> Result<(), String> {
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;\
         Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
        url.replace('\'', "''"),
        dest.display().to_string().replace('\'', "''")
    );
    let ok = cmd("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script.as_str()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err("Unduhan gagal.".into())
    }
}

fn download<F: Fn(u64)>(url: &str, dest: &Path, size: u64, progress: F) -> Result<(), String> {
    let _ = std::fs::remove_file(dest);
    let dest_s = dest.display().to_string();
    let mut child = match cmd(curl_name())
        .args(["-sSL", "--max-time", "900", "-o", dest_s.as_str(), url])
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return ps_download(url, dest),
    };
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                return if st.success() { Ok(()) } else { Err("Unduhan gagal.".into()) };
            }
            Ok(None) => {
                if size > 0 {
                    let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                    progress((got * 100 / size).min(99));
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(format!("Unduhan gagal: {e}")),
        }
    }
}

/// Pastikan file hasil unduh memang exe utuh.
fn verify(path: &Path, size: u64) -> Result<(), String> {
    let data_len = std::fs::metadata(path).map(|m| m.len()).map_err(|e| e.to_string())?;
    if data_len < 1_000_000 || (size > 0 && data_len != size) {
        return Err("File unduhan tidak lengkap.".into());
    }
    let mut head = [0u8; 2];
    use std::io::Read;
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| e.to_string())?;
    if &head != b"MZ" {
        return Err("File unduhan bukan exe.".into());
    }
    Ok(())
}

/// Ganti exe yang sedang jalan dengan file baru. Exe lama diganti nama jadi *.old (boleh walau sedang jalan).
fn replace_self(new_file: &Path) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut old = me.clone().into_os_string();
    old.push(".old");
    let old = PathBuf::from(old);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).map_err(|e| format!("Gagal mengganti exe lama: {e}"))?;
    if let Err(e) = std::fs::copy(new_file, &me) {
        let _ = std::fs::rename(&old, &me); // kembalikan
        return Err(format!("Gagal menulis exe baru: {e}"));
    }
    Ok(me)
}

/// Unduh versi terbaru, ganti exe, jalan ulang. `on_done` dipanggil setelah exe baru dijalankan (untuk menutup app ini).
pub fn install_async<F, D>(emit: F, on_done: D)
where
    F: Fn(Value) + Send + 'static,
    D: FnOnce() + Send + 'static,
{
    std::thread::spawn(move || {
        let current = env!("CARGO_PKG_VERSION");
        let fail = |text: String| emit(json!({ "type": "update", "state": "error", "current": current, "text": text }));
        let repo = match repo() {
            Some(r) => r,
            None => return fail("Repo update belum diatur di build ini.".into()),
        };
        let rel = match latest_release(repo) {
            Ok(r) => r,
            Err(e) => return fail(e),
        };
        if !is_newer(&rel.tag, current) {
            return emit(json!({ "type": "update", "state": "latest", "current": current }));
        }
        let dest = std::env::temp_dir().join("opencld-update.exe");
        emit(json!({ "type": "update", "state": "downloading", "pct": 0 }));
        let res = download(&rel.asset_url, &dest, rel.size, |pct| {
            emit(json!({ "type": "update", "state": "downloading", "pct": pct }));
        });
        if let Err(e) = res {
            return fail(e);
        }
        if let Err(e) = verify(&dest, rel.size) {
            let _ = std::fs::remove_file(&dest);
            return fail(e);
        }
        emit(json!({ "type": "update", "state": "installing" }));
        let me = match replace_self(&dest) {
            Ok(p) => p,
            Err(e) => return fail(e),
        };
        let _ = std::fs::remove_file(&dest);
        if Command::new(&me).arg("--updated").spawn().is_err() {
            return fail("Update terpasang, tapi gagal menjalankan ulang. Buka OpenCLD manual.".into());
        }
        std::thread::sleep(Duration::from_millis(400));
        on_done();
    });
}
