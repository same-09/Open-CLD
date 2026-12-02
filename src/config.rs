use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// "chrome" | "edge" | "brave"
    pub browser: String,
    pub message: String,
    pub url: String,
    /// detik tunggu halaman load
    pub load_wait: u64,
    /// detik antar cek "terkirim"
    pub check_gap: u64,
    /// maksimal coba Enter + cek
    pub max_tries: u32,
    /// detik tunggu setelah terkirim, sebelum tutup
    pub save_wait: u64,
    /// detik jeda antar profile
    pub gap_between: u64,
    /// "tab" = tutup window/tab Claude (window sendiri), "none" = jangan tutup ("window" lama dianggap "tab")
    pub close_mode: String,
    /// belum login ke Claude (diarahkan ke login): langsung tutup browser
    pub close_logged_out: bool,
    /// sembunyikan window app saat jalan (supaya browser di depan)
    pub hide_on_run: bool,
    /// folder profile yang dipilih, mis. "Default", "Profile 2"
    pub selected: Vec<String>,
    /// jalan otomatis sesuai jam
    pub schedule_enabled: bool,
    /// jam jalan, format "HH:MM" (24 jam), mis. ["06:00", "18:00"]
    pub schedule_times: Vec<String>,
    /// mulai bersama Windows (langsung ke tray)
    pub autostart: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            browser: "chrome".into(),
            message: "hi".into(),
            url: "https://claude.ai/new".into(),
            load_wait: 6,
            check_gap: 3,
            max_tries: 15,
            save_wait: 3,
            gap_between: 2,
            close_mode: "tab".into(),
            close_logged_out: true,
            hide_on_run: true,
            selected: vec![],
            schedule_enabled: false,
            schedule_times: vec!["06:00".into(), "18:00".into()],
            autostart: false,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let new = base.join("opencld");
    // migrasi dari nama lama supaya pengaturan tidak hilang
    let old = base.join("claude-hi-tray");
    if !new.exists() && old.exists() {
        let _ = std::fs::rename(&old, &new);
    }
    new
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir())?;
    let s = serde_json::to_string_pretty(cfg).unwrap_or_default();
    std::fs::write(config_path(), s)
}
