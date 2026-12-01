use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Profile {
    /// nama folder profile, mis. "Default", "Profile 2"
    pub dir: String,
    /// nama profile yang tampil di Chrome, mis. "Dummy"
    pub name: String,
    /// email akun Google di profile (kosong kalau tidak login)
    pub email: String,
}

/// Folder data browser (berisi file "Local State").
pub fn user_data_dir(browser: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        let sub = match browser {
            "edge" => r"Microsoft\Edge\User Data",
            "brave" => r"BraveSoftware\Brave-Browser\User Data",
            _ => r"Google\Chrome\User Data",
        };
        Some(local.join(sub))
    }
    #[cfg(target_os = "macos")]
    {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let sub = match browser {
            "edge" => "Library/Application Support/Microsoft Edge",
            "brave" => "Library/Application Support/BraveSoftware/Brave-Browser",
            _ => "Library/Application Support/Google/Chrome",
        };
        Some(home.join(sub))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let sub = match browser {
            "edge" => ".config/microsoft-edge",
            "brave" => ".config/BraveSoftware/Brave-Browser",
            _ => ".config/google-chrome",
        };
        Some(home.join(sub))
    }
}

/// Cari file exe browser.
pub fn browser_exe(browser: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let rel = match browser {
            "edge" => r"Microsoft\Edge\Application\msedge.exe",
            "brave" => r"BraveSoftware\Brave-Browser\Application\brave.exe",
            _ => r"Google\Chrome\Application\chrome.exe",
        };
        for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                let p = PathBuf::from(base).join(rel);
                if p.exists() {
                    return Some(p);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        let names: &[&str] = match browser {
            "edge" => &["microsoft-edge"],
            "brave" => &["brave-browser", "brave"],
            _ => &["google-chrome", "chromium", "chromium-browser"],
        };
        let path = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path) {
            for n in names {
                let p = dir.join(n);
                if p.exists() {
                    return Some(p);
                }
            }
        }
        None
    }
}

/// Parse isi "Local State" jadi daftar profile.
pub fn parse_local_state(json: &str) -> Vec<Profile> {
    let v: serde_json::Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let cache = match v.pointer("/profile/info_cache").and_then(|c| c.as_object()) {
        Some(c) => c,
        None => return vec![],
    };
    let mut out: Vec<Profile> = cache
        .iter()
        .map(|(dir, info)| {
            let s = |k: &str| {
                info.get(k)
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            Profile {
                dir: dir.clone(),
                name: s("name"),
                email: s("user_name"),
            }
        })
        .collect();
    // "Default" dulu, lalu urut angka "Profile N"
    out.sort_by_key(|p| {
        let n = p
            .dir
            .strip_prefix("Profile ")
            .and_then(|x| x.parse::<u32>().ok())
            .unwrap_or(0);
        (p.dir != "Default", n, p.dir.clone())
    });
    out
}

pub fn scan(browser: &str) -> Result<Vec<Profile>, String> {
    let dir = user_data_dir(browser).ok_or("folder data browser tidak ketemu")?;
    let path = dir.join("Local State");
    let txt = std::fs::read_to_string(&path)
        .map_err(|e| format!("gagal baca {}: {e}", path.display()))?;
    let list = parse_local_state(&txt);
    if list.is_empty() {
        Err("tidak ada profile di Local State".into())
    } else {
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_profiles() {
        let j = r#"{"profile":{"info_cache":{
            "Profile 10":{"name":"Z","user_name":""},
            "Profile 2":{"name":"Dummy","user_name":"dummy@gmail.com"},
            "Default":{"name":"han","user_name":"han@gmail.com"}
        }}}"#;
        let p = parse_local_state(j);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].dir, "Default");
        assert_eq!(p[1].dir, "Profile 2");
        assert_eq!(p[1].email, "dummy@gmail.com");
        assert_eq!(p[2].dir, "Profile 10");
    }

    #[test]
    fn parse_bad() {
        assert!(parse_local_state("bukan json").is_empty());
        assert!(parse_local_state("{}").is_empty());
    }
}
