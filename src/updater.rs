use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const GITHUB_REPO: &str = "danissuees/fihhlab";

#[cfg(target_os = "windows")]
const ASSET_NAME: &str = "fihhlab-windows-x86_64.exe";
#[cfg(target_os = "windows")]
const SHA_ASSET_NAME: &str = "fihhlab-windows-x86_64.exe.sha256";

#[cfg(not(target_os = "windows"))]
const ASSET_NAME: &str = "fihhlab-linux-x86_64";
#[cfg(not(target_os = "windows"))]
const SHA_ASSET_NAME: &str = "fihhlab-linux-x86_64.sha256";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading,
    Error(String),
}

#[derive(Clone)]
pub struct UpdaterHandle {
    state: Arc<Mutex<UpdateState>>,
}

impl UpdaterHandle {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::Idle)),
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state.lock().map(|g| g.clone()).unwrap_or(UpdateState::Idle)
    }

    pub fn check_async(&self, silent_errors: bool) {
        {
            let Ok(mut g) = self.state.lock() else { return };
            if matches!(*g, UpdateState::Checking | UpdateState::Downloading) {
                return;
            }
            *g = UpdateState::Checking;
        }
        let st = self.state.clone();
        std::thread::spawn(move || {
            let res = fetch_latest_release();
            if let Ok(mut g) = st.lock() {
                match res {
                    Ok(Some(info)) => *g = UpdateState::Available(info),
                    Ok(None) => {
                        *g = if silent_errors {
                            UpdateState::Idle
                        } else {
                            UpdateState::UpToDate
                        };
                    }
                    Err(e) => {
                        if silent_errors {
                            *g = UpdateState::Idle;
                        } else {
                            *g = UpdateState::Error(e);
                        }
                    }
                }
            }
        });
    }

    pub fn install_and_restart_async(&self, info: ReleaseInfo) {
        {
            let Ok(mut g) = self.state.lock() else { return };
            if matches!(*g, UpdateState::Downloading) {
                return;
            }
            *g = UpdateState::Downloading;
        }
        let st = self.state.clone();
        std::thread::spawn(move || {
            match download_verify_and_replace(&info) {
                Ok(new_exe) => {
                    let _ = Command::new(&new_exe).spawn();
                    std::process::exit(0);
                }
                Err(e) => {
                    if let Ok(mut g) = st.lock() {
                        *g = UpdateState::Error(e);
                    }
                }
            }
        });
    }
}

/// Removes any leftover `.old` binary from a previous self-update.
pub fn cleanup_old_binary() {
    if let Ok(cur) = std::env::current_exe() {
        let old = old_backup_path(&cur);
        if old.exists() {
            let _ = std::fs::remove_file(&old);
        }
    }
}

fn old_backup_path(exe: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        exe.with_extension("old.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut s = exe.as_os_str().to_os_string();
        s.push(".old");
        PathBuf::from(s)
    }
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let maj = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let min = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pat = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (maj, min, pat)
}

fn is_newer_version(remote: &str, local: &str) -> bool {
    parse_semver(remote) > parse_semver(local)
}

fn http_get_text(url: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("curl.exe")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "-H",
                "User-Agent: fihhlab-updater",
                "-H",
                "Accept: application/vnd.github+json",
                url,
            ])
            .creation_flags(0x08000000)
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                return String::from_utf8(o.stdout).map_err(|_| "INVALID UTF8".to_string());
            }
        }
        // Fallback to PowerShell Invoke-WebRequest
        let ps = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!(
                    "$ProgressPreference='SilentlyContinue'; (Invoke-WebRequest -UseBasicParsing -TimeoutSec 12 -Headers @{{'User-Agent'='fihhlab-updater'}} -Uri '{}').Content",
                    url
                ),
            ])
            .creation_flags(0x08000000)
            .output()
            .map_err(|_| "OFFLINE".to_string())?;
        if ps.status.success() {
            String::from_utf8(ps.stdout).map_err(|_| "INVALID UTF8".to_string())
        } else {
            Err("UPDATE CHECK FAILED".to_string())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "-H",
                "User-Agent: fihhlab-updater",
                "-H",
                "Accept: application/vnd.github+json",
                url,
            ])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                return String::from_utf8(o.stdout).map_err(|_| "INVALID UTF8".to_string());
            }
        }
        let wg = Command::new("wget")
            .args(["-qO-", "--timeout=12", "--header=User-Agent: fihhlab-updater", url])
            .output()
            .map_err(|_| "OFFLINE".to_string())?;
        if wg.status.success() {
            String::from_utf8(wg.stdout).map_err(|_| "INVALID UTF8".to_string())
        } else {
            Err("UPDATE CHECK FAILED".to_string())
        }
    }
}

fn http_download_file(url: &str, dest: &Path) -> Result<(), String> {
    let dest_s = dest.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("curl.exe")
            .args([
                "-fsSL",
                "--max-time",
                "180",
                "-H",
                "User-Agent: fihhlab-updater",
                "-o",
                &dest_s,
                url,
            ])
            .creation_flags(0x08000000)
            .status();
        if let Ok(s) = out {
            if s.success() && dest.exists() {
                return Ok(());
            }
        }
        let ps = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!(
                    "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 -Headers @{{'User-Agent'='fihhlab-updater'}} -Uri '{}' -OutFile '{}'",
                    url, dest_s
                ),
            ])
            .creation_flags(0x08000000)
            .status()
            .map_err(|_| "DOWNLOAD FAILED".to_string())?;
        if ps.success() && dest.exists() {
            Ok(())
        } else {
            Err("DOWNLOAD FAILED".to_string())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "180",
                "-H",
                "User-Agent: fihhlab-updater",
                "-o",
                &dest_s,
                url,
            ])
            .status();
        if let Ok(s) = out {
            if s.success() && dest.exists() {
                return Ok(());
            }
        }
        let wg = Command::new("wget")
            .args(["-q", "--timeout=180", "-O", &dest_s, url])
            .status()
            .map_err(|_| "DOWNLOAD FAILED".to_string())?;
        if wg.success() && dest.exists() {
            Ok(())
        } else {
            Err("DOWNLOAD FAILED".to_string())
        }
    }
}

fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let idx = json.find(&pat)?;
    let rest = json[idx + pat.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_asset_url(json: &str, asset_filename: &str) -> Option<String> {
    let mut search = json;
    let needle = "\"browser_download_url\"";
    while let Some(pos) = search.find(needle) {
        let rest = search[pos + needle.len()..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('"') {
                if let Some(end) = rest.find('"') {
                    let url = &rest[..end];
                    if url.ends_with(asset_filename) {
                        return Some(url.to_string());
                    }
                    search = &rest[end + 1..];
                    continue;
                }
            }
        }
        search = &search[pos + needle.len()..];
    }
    None
}

fn fetch_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let body = http_get_text(&url)?;
    let tag = extract_json_str(&body, "tag_name").ok_or_else(|| "NO RELEASES YET".to_string())?;
    let local = env!("CARGO_PKG_VERSION");
    if !is_newer_version(&tag, local) {
        return Ok(None);
    }
    let dl = extract_asset_url(&body, ASSET_NAME)
        .ok_or_else(|| format!("NO ASSET {}", ASSET_NAME))?;
    let sha = extract_asset_url(&body, SHA_ASSET_NAME);
    Ok(Some(ReleaseInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        tag,
        download_url: dl,
        sha256_url: sha,
    }))
}

fn download_verify_and_replace(info: &ReleaseInfo) -> Result<PathBuf, String> {
    let cur_exe = std::env::current_exe().map_err(|_| "CANNOT LOCATE EXE".to_string())?;
    let parent = cur_exe.parent().ok_or_else(|| "INVALID EXE DIR".to_string())?;
    let tmp_path = parent.join("fihhlab_update.tmp");
    let _ = std::fs::remove_file(&tmp_path);

    http_download_file(&info.download_url, &tmp_path)?;

    // Verify SHA-256 if published alongside the release asset
    if let Some(ref sha_url) = info.sha256_url {
        let sha_txt = http_get_text(sha_url)?;
        if let Some(expected) = sha_txt.split_whitespace().next() {
            let expected_low = expected.trim().to_ascii_lowercase();
            if expected_low.len() == 64 {
                let bytes = std::fs::read(&tmp_path).map_err(|_| "READ FAILED".to_string())?;
                let actual = sha256_hex(&bytes);
                if actual != expected_low {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err("SHA256 MISMATCH".to_string());
                }
            }
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o755));
        std::fs::rename(&tmp_path, &cur_exe).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("REPLACE ERR: {}", e)
        })?;
    }

    #[cfg(target_os = "windows")]
    {
        let old_path = old_backup_path(&cur_exe);
        let _ = std::fs::remove_file(&old_path);
        std::fs::rename(&cur_exe, &old_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("RENAME ERR: {}", e)
        })?;
        if let Err(e) = std::fs::rename(&tmp_path, &cur_exe) {
            let _ = std::fs::rename(&old_path, &cur_exe);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!("INSTALL ERR: {}", e));
        }
    }

    Ok(cur_exe)
}

// Compact pure-Rust SHA-256 (FIPS 180-4) — zero external dependencies
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{:08x}", word));
    }
    hex
}
