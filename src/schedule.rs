use chrono::Local;

/// "HH:MM" valid? (00:00 - 23:59)
fn valid(t: &str) -> bool {
    let mut it = t.split(':');
    let (h, m) = (it.next(), it.next());
    if it.next().is_some() {
        return false;
    }
    match (h.and_then(|x| x.parse::<u32>().ok()), m.and_then(|x| x.parse::<u32>().ok())) {
        (Some(h), Some(m)) => h < 24 && m < 60 && t.len() == 5,
        _ => false,
    }
}

/// Buang jam rusak, buang dobel, urutkan.
pub fn normalize(times: &[String]) -> Vec<String> {
    let mut v: Vec<String> = times.iter().map(|t| t.trim().to_string()).filter(|t| valid(t)).collect();
    v.sort();
    v.dedup();
    v
}

/// Kalau sekarang cocok salah satu jam, balikin kunci unik menit ini ("2026-12-01 18:00").
/// Dipakai supaya satu jadwal tidak jalan dua kali dalam menit yang sama.
pub fn due_key(times: &[String]) -> Option<String> {
    let now = Local::now();
    let hm = now.format("%H:%M").to_string();
    if times.iter().any(|t| *t == hm) {
        Some(now.format("%Y-%m-%d %H:%M").to_string())
    } else {
        None
    }
}

/// Mulai bersama Windows, pakai exe yang sedang jalan.
pub fn set_autostart(on: bool) {
    let exe = std::env::current_exe().unwrap_or_default();
    set_autostart_path(on, &exe);
}

/// Mulai bersama Windows (registry HKCU Run) untuk exe tertentu.
/// Dipakai setup supaya yang dijalankan adalah salinan terpasang. Di OS lain tidak ngapa-ngapain.
pub fn set_autostart_path(on: bool, exe: &std::path::Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const NO_WINDOW: u32 = 0x0800_0000;
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if on {
            let value = format!("\"{}\" --tray", exe.display());
            let _ = Command::new("reg")
                .args(["add", KEY, "/v", "OpenCLD", "/t", "REG_SZ", "/d", &value, "/f"])
                .creation_flags(NO_WINDOW)
                .status();
        } else {
            let _ = Command::new("reg")
                .args(["delete", KEY, "/v", "OpenCLD", "/f"])
                .creation_flags(NO_WINDOW)
                .status();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (on, exe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_times() {
        let v = vec![
            "18:00".to_string(),
            "06:00".to_string(),
            "6:00".to_string(),
            "24:00".to_string(),
            "12:60".to_string(),
            "abc".to_string(),
            "06:00".to_string(),
            " 07:30 ".to_string(),
        ];
        assert_eq!(normalize(&v), vec!["06:00", "07:30", "18:00"]);
    }

    #[test]
    fn due_now() {
        let now = Local::now().format("%H:%M").to_string();
        assert!(due_key(&[now]).is_some());
        assert!(due_key(&[]).is_none());
    }
}
