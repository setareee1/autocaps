use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const GITHUB_RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/setareee1/autocaps/releases/latest";
pub const GITHUB_RELEASES_LIST_API: &str =
    "https://api.github.com/repos/setareee1/autocaps/releases?per_page=10";
pub const GITHUB_RELEASES_LATEST_PAGE: &str =
    "https://github.com/setareee1/autocaps/releases/latest";
pub const GITHUB_RELEASES_DOWNLOAD_BASE: &str =
    "https://github.com/setareee1/autocaps/releases/download";
pub const OFFICIAL_RELEASES_PAGE: &str = "https://github.com/setareee1/autocaps/releases";

pub const API_RATE_LIMIT_BACKOFF_SECS: u64 = 15 * 60;
pub const AUTO_CHECK_CACHE_TTL_SECS: u64 = 30 * 60;
pub const MANUAL_CHECK_COOLDOWN_SECS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre_release: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let no_prefix = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        // Strip optional "+build" metadata before comparison per SemVer 2.0.0.
        let main_and_pre = no_prefix.split('+').next()?.trim();
        if main_and_pre.is_empty() {
            return None;
        }

        let (core, pre_release) = match main_and_pre.split_once('-') {
            Some((c, pre)) => {
                if pre.trim().is_empty() {
                    return None;
                }
                (c, Some(pre.to_string()))
            }
            None => (main_and_pre, None),
        };

        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }

        Some(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        self.pre_release.is_some()
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pre_release {
            Some(pre) => write!(f, "{}.{}.{}-{}", self.major, self.minor, self.patch, pre),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.major.cmp(&other.major) {
            Ordering::Equal => {}
            ord => return ord,
        }
        match self.minor.cmp(&other.minor) {
            Ordering::Equal => {}
            ord => return ord,
        }
        match self.patch.cmp(&other.patch) {
            Ordering::Equal => {}
            ord => return ord,
        }

        match (&self.pre_release, &other.pre_release) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => compare_prerelease(a, b),
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut a_ids = a.split('.');
    let mut b_ids = b.split('.');
    loop {
        match (a_ids.next(), b_ids.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ai), Some(bi)) => {
                let ord = match (ai.parse::<u64>(), bi.parse::<u64>()) {
                    (Ok(an), Ok(bn)) => an.cmp(&bn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => ai.cmp(bi),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub update_available: bool,
    pub skipped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedUpdateOutcome {
    pub result: UpdateCheckResult,
    pub checked_at_unix: u64,
    pub from_cache: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UpdateCache {
    pub checked_at_unix: u64,
    pub latest_version: String,
    pub release_url: String,
    pub api_rate_limited_until_unix: u64,
    pub source: String,
}

impl UpdateCache {
    pub fn cache_path() -> Option<PathBuf> {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join("autocaps").join("update_cache.json"));
            }
        }
        dirs::cache_dir().map(|d| d.join("autocaps").join("update_cache.json"))
    }

    pub fn load_default() -> Self {
        Self::cache_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_default(&self) {
        let Some(path) = Self::cache_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Ensures an update URL points strictly to the official GitHub releases pages for this project.
pub fn is_safe_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed == OFFICIAL_RELEASES_PAGE
        || trimmed.starts_with("https://github.com/setareee1/autocaps/releases/")
}

pub fn sanitize_release_url(url: &str) -> String {
    if is_safe_release_url(url) {
        url.trim().to_string()
    } else {
        OFFICIAL_RELEASES_PAGE.to_string()
    }
}

/// Evaluates GitHub Releases API JSON (either a single release object from `/releases/latest`
/// or an array from `/releases`), ignoring drafts and prereleases.
pub fn evaluate_releases_json(
    current_version: &str,
    skipped_version: &str,
    json_body: &str,
) -> Result<UpdateCheckResult, String> {
    let current = SemVer::parse(current_version)
        .ok_or_else(|| format!("invalid current version: {current_version}"))?;

    let releases: Vec<GitHubRelease> = if json_body.trim_start().starts_with('[') {
        serde_json::from_str(json_body).map_err(|e| format!("failed to parse releases JSON: {e}"))?
    } else {
        let single: GitHubRelease = serde_json::from_str(json_body)
            .map_err(|e| format!("failed to parse release JSON: {e}"))?;
        vec![single]
    };

    let mut best: Option<(SemVer, GitHubRelease)> = None;
    for rel in releases {
        if rel.draft || rel.prerelease {
            continue;
        }
        let Some(ver) = SemVer::parse(&rel.tag_name) else {
            continue;
        };
        if ver.is_prerelease() {
            continue;
        }
        let replace = match &best {
            None => true,
            Some((best_ver, _)) => ver > *best_ver,
        };
        if replace {
            best = Some((ver, rel));
        }
    }

    let Some((latest_ver, latest_rel)) = best else {
        return Ok(UpdateCheckResult {
            current_version: current.to_string(),
            latest_version: current.to_string(),
            release_url: OFFICIAL_RELEASES_PAGE.to_string(),
            update_available: false,
            skipped: false,
        });
    };

    let update_available = latest_ver > current;
    let skipped = if let Some(skip) = SemVer::parse(skipped_version) {
        update_available && skip == latest_ver
    } else {
        false
    };

    Ok(UpdateCheckResult {
        current_version: current.to_string(),
        latest_version: latest_ver.to_string(),
        release_url: sanitize_release_url(&latest_rel.html_url),
        update_available,
        skipped,
    })
}

fn evaluate_tag_version(
    current_version: &str,
    skipped_version: &str,
    tag_or_version: &str,
    release_url: &str,
) -> Result<UpdateCheckResult, String> {
    let current = SemVer::parse(current_version)
        .ok_or_else(|| format!("invalid current version: {current_version}"))?;
    let latest_ver = SemVer::parse(tag_or_version)
        .ok_or_else(|| format!("invalid release version: {tag_or_version}"))?;
    if latest_ver.is_prerelease() {
        return Err(format!("latest tag '{tag_or_version}' is a prerelease"));
    }
    let update_available = latest_ver > current;
    let skipped = if let Some(skip) = SemVer::parse(skipped_version) {
        update_available && skip == latest_ver
    } else {
        false
    };
    Ok(UpdateCheckResult {
        current_version: current.to_string(),
        latest_version: latest_ver.to_string(),
        release_url: sanitize_release_url(release_url),
        update_available,
        skipped,
    })
}

/// Evaluates the effective URL from `/releases/latest` redirect (`.../releases/tag/vX.Y.Z`).
pub fn evaluate_redirect_url(
    current_version: &str,
    skipped_version: &str,
    effective_url: &str,
) -> Result<UpdateCheckResult, String> {
    let clean = effective_url
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let tag = clean
        .rsplit_once("/releases/tag/")
        .map(|(_, t)| t)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("unexpected redirect target from GitHub: {effective_url}"))?;

    let canonical_url = format!("{OFFICIAL_RELEASES_PAGE}/tag/{tag}");
    evaluate_tag_version(current_version, skipped_version, tag, &canonical_url)
}

#[derive(Debug, Clone)]
pub enum ApiFetchOutcome {
    Ok(String),
    RateLimited { status: u16, detail: String },
    Error(String),
}

/// Pure resolver unifying cache cooldown, API rate-limit backoff (HTTP 403/429),
/// and `/releases/latest` redirect fallback across GUI, CLI, and daemon.
pub fn resolve_update_check<FApi, FRedir>(
    current_version: &str,
    skipped_version: &str,
    manual: bool,
    bypass_cache: bool,
    now_unix: u64,
    cache: &mut UpdateCache,
    mut fetch_api: FApi,
    mut fetch_redirect: FRedir,
) -> Result<UnifiedUpdateOutcome, String>
where
    FApi: FnMut() -> ApiFetchOutcome,
    FRedir: FnMut() -> Result<String, String>,
{
    if !bypass_cache && !cache.latest_version.is_empty() && cache.checked_at_unix > 0 {
        let ttl = if manual {
            MANUAL_CHECK_COOLDOWN_SECS
        } else {
            AUTO_CHECK_CACHE_TTL_SECS
        };
        if now_unix.saturating_sub(cache.checked_at_unix) < ttl {
            if let Ok(result) = evaluate_tag_version(
                current_version,
                skipped_version,
                &cache.latest_version,
                &cache.release_url,
            ) {
                return Ok(UnifiedUpdateOutcome {
                    result,
                    checked_at_unix: cache.checked_at_unix,
                    from_cache: true,
                    source: "cache".to_string(),
                });
            }
        }
    }

    let api_err: Option<String>;
    let api_backed_off = now_unix < cache.api_rate_limited_until_unix;

    if !api_backed_off {
        match fetch_api() {
            ApiFetchOutcome::Ok(json_body) => {
                match evaluate_releases_json(current_version, skipped_version, &json_body) {
                    Ok(res) => {
                        cache.checked_at_unix = now_unix;
                        cache.latest_version = res.latest_version.clone();
                        cache.release_url = res.release_url.clone();
                        cache.api_rate_limited_until_unix = 0;
                        cache.source = "api".to_string();
                        return Ok(UnifiedUpdateOutcome {
                            result: res,
                            checked_at_unix: now_unix,
                            from_cache: false,
                            source: "api".to_string(),
                        });
                    }
                    Err(e) => {
                        api_err = Some(e);
                    }
                }
            }
            ApiFetchOutcome::RateLimited { status, detail } => {
                cache.api_rate_limited_until_unix = now_unix.saturating_add(API_RATE_LIMIT_BACKOFF_SECS);
                api_err = Some(format!("HTTP {status}: {detail}"));
            }
            ApiFetchOutcome::Error(e) => {
                api_err = Some(e);
            }
        }
    } else {
        api_err = Some("GitHub API rate-limit backoff active".to_string());
    }

    match fetch_redirect() {
        Ok(effective_url) => {
            let res = evaluate_redirect_url(current_version, skipped_version, &effective_url)?;
            cache.checked_at_unix = now_unix;
            cache.latest_version = res.latest_version.clone();
            cache.release_url = res.release_url.clone();
            cache.source = "redirect_fallback".to_string();
            Ok(UnifiedUpdateOutcome {
                result: res,
                checked_at_unix: now_unix,
                from_cache: false,
                source: "redirect_fallback".to_string(),
            })
        }
        Err(redir_err) => {
            if let Some(ae) = api_err {
                Err(format!(
                    "Unable to check GitHub Releases ({ae}; fallback failed: {redir_err})"
                ))
            } else {
                Err(format!("Unable to check GitHub Releases ({redir_err})"))
            }
        }
    }
}

/// Shared network update checker used by daemon, CLI, and GUI.
pub fn check_updates_unified(
    current_version: &str,
    skipped_version: &str,
    manual: bool,
    bypass_cache: bool,
) -> Result<UnifiedUpdateOutcome, String> {
    let now_unix = now_unix_secs();
    let mut cache = UpdateCache::load_default();
    let ua = format!("AutoCaps/{current_version}");
    let out = resolve_update_check(
        current_version,
        skipped_version,
        manual,
        bypass_cache,
        now_unix,
        &mut cache,
        || transport::fetch_api_json(&ua),
        || transport::fetch_latest_redirect_url(&ua),
    );
    cache.save_default();
    out
}

pub fn windows_setup_url_for_version(version: &str) -> String {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    format!("{GITHUB_RELEASES_DOWNLOAD_BASE}/v{clean}/AutoCaps-Setup-x64.exe")
}

pub fn checksums_url_for_version(version: &str) -> String {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    format!("{GITHUB_RELEASES_DOWNLOAD_BASE}/v{clean}/SHA256SUMS.txt")
}

/// Computes lowercase hex SHA-256 digest using pure FIPS 180-4 implementation.
pub fn sha256_bytes(data: &[u8]) -> String {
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
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let vals = [a, b, c, d, e, f, g, hh];
        for (dst, val) in h.iter_mut().zip(vals) {
            *dst = dst.wrapping_add(val);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(out, "{word:08x}");
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    Ok(sha256_bytes(&buf))
}

pub fn parse_sha256_for_filename(sums_text: &str, filename: &str) -> Result<String, String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let normalized_name = name.trim_start_matches(['.', '/', '*']);
        if normalized_name == filename {
            let lower = hash.to_ascii_lowercase();
            if lower.len() == 64 && lower.chars().all(|c| c.is_ascii_hexdigit()) {
                return Ok(lower);
            }
            return Err(format!("malformed SHA256 checksum for {filename}"));
        }
    }
    Err(format!("SHA256 entry for '{filename}' not found in SHA256SUMS.txt"))
}

pub fn verify_file_sha256(file_path: &Path, sums_text: &str, filename: &str) -> Result<String, String> {
    let expected = parse_sha256_for_filename(sums_text, filename)?;
    let actual = sha256_file(file_path)?;
    if actual != expected {
        return Err(format!(
            "SHA256 mismatch for {filename} (expected {expected}, got {actual})"
        ));
    }
    Ok(actual)
}

#[cfg(windows)]
pub fn download_verified_windows_setup(
    version: &str,
    dest_dir: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("failed to create update directory {}: {e}", dest_dir.display()))?;
    let ua = format!("AutoCaps/{}", env!("CARGO_PKG_VERSION"));
    let sums_url = checksums_url_for_version(version);
    let setup_url = windows_setup_url_for_version(version);
    let sums_text = transport::download_text_windows(&ua, &sums_url)?;

    let setup_path = dest_dir.join("AutoCaps-Setup-x64.exe");
    let _ = fs::remove_file(&setup_path);
    if let Err(e) = transport::download_file_windows(&ua, &setup_url, &setup_path, &mut progress) {
        let _ = fs::remove_file(&setup_path);
        return Err(e);
    }

    if let Err(e) = verify_file_sha256(&setup_path, &sums_text, "AutoCaps-Setup-x64.exe") {
        let _ = fs::remove_file(&setup_path);
        return Err(e);
    }
    Ok(setup_path)
}

#[cfg(unix)]
mod transport {
    use super::*;
    use std::process::Command;

    pub fn fetch_api_json(user_agent: &str) -> ApiFetchOutcome {
        let output = match Command::new("curl")
            .args([
                "-sS",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--connect-timeout",
                "8",
                "--max-time",
                "15",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                &format!("User-Agent: {user_agent}"),
                "-w",
                "\n%{http_code}",
                GITHUB_RELEASES_LATEST_API,
            ])
            .output()
        {
            Ok(o) => o,
            Err(e) => return ApiFetchOutcome::Error(format!("failed to run curl: {e}")),
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return ApiFetchOutcome::Error(if stderr.is_empty() {
                format!("curl failed ({})", output.status)
            } else {
                stderr
            });
        }

        let raw = String::from_utf8_lossy(&output.stdout);
        let Some((body, code_str)) = raw.rsplit_once('\n') else {
            return ApiFetchOutcome::Error("unexpected HTTP response format from curl".to_string());
        };
        let status: u16 = code_str.trim().parse().unwrap_or(0);
        match status {
            200..=299 => ApiFetchOutcome::Ok(body.to_string()),
            403 | 429 => ApiFetchOutcome::RateLimited {
                status,
                detail: "GitHub API rate limit exceeded".to_string(),
            },
            _ => ApiFetchOutcome::Error(format!("GitHub API returned HTTP {status}")),
        }
    }

    pub fn fetch_latest_redirect_url(user_agent: &str) -> Result<String, String> {
        let output = Command::new("curl")
            .args([
                "-fsSLI",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--connect-timeout",
                "8",
                "--max-time",
                "15",
                "-o",
                "/dev/null",
                "-w",
                "%{url_effective}",
                "-A",
                user_agent,
                GITHUB_RELEASES_LATEST_PAGE,
            ])
            .output()
            .map_err(|e| format!("failed to run curl: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("HTTP request failed ({})", output.status)
            } else {
                stderr
            });
        }

        let effective = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if effective.is_empty() {
            return Err("empty redirect URL from GitHub".to_string());
        }
        Ok(effective)
    }
}

#[cfg(windows)]
mod transport {
    use super::*;
    use std::ffi::c_void;
    use std::io::Write;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
        WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_CONTENT_LENGTH,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
    };

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn split_https_url(url: &str) -> Result<(&str, &str), String> {
        let rest = url
            .strip_prefix("https://")
            .ok_or_else(|| format!("only HTTPS URLs are supported: {url}"))?;
        match rest.split_once('/') {
            Some((host, path)) => Ok((host, path)),
            None => Ok((rest, "")),
        }
    }

    unsafe fn query_status_code(req: *mut c_void) -> Result<u32, String> {
        let mut status_code: u32 = 0;
        let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("WinHttpQueryHeaders failed: {e}"))?;
        Ok(status_code)
    }

    unsafe fn query_header_string(req: *mut c_void, flag: u32) -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut byte_len = (buf.len() * 2) as u32;
        if WinHttpQueryHeaders(
            req,
            flag,
            PCWSTR::null(),
            Some(buf.as_mut_ptr().cast()),
            &mut byte_len,
            std::ptr::null_mut(),
        )
        .is_err()
        {
            return None;
        }
        let wide_len = (byte_len as usize) / 2;
        Some(
            String::from_utf16_lossy(&buf[..wide_len])
                .trim_end_matches('\0')
                .to_string(),
        )
    }

    pub fn fetch_api_json(user_agent: &str) -> ApiFetchOutcome {
        match fetch_https_raw(
            user_agent,
            "api.github.com",
            "GET",
            "/repos/setareee1/autocaps/releases/latest",
            true,
            true,
            &mut |_, _| {},
        ) {
            Ok((status, bytes, _)) => match status {
                200..=299 => match String::from_utf8(bytes) {
                    Ok(s) => ApiFetchOutcome::Ok(s),
                    Err(e) => ApiFetchOutcome::Error(format!("invalid UTF-8 from GitHub API: {e}")),
                },
                403 | 429 => ApiFetchOutcome::RateLimited {
                    status: status as u16,
                    detail: "GitHub API rate limit exceeded".to_string(),
                },
                _ => ApiFetchOutcome::Error(format!("GitHub API returned HTTP {status}")),
            },
            Err(e) => ApiFetchOutcome::Error(e),
        }
    }

    pub fn fetch_latest_redirect_url(user_agent: &str) -> Result<String, String> {
        let (status, _bytes, location) = fetch_https_raw(
            user_agent,
            "github.com",
            "HEAD",
            "/setareee1/autocaps/releases/latest",
            false,
            false,
            &mut |_, _| {},
        )?;
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = location {
                if loc.contains("/releases/tag/") {
                    return Ok(loc);
                }
            }
        }
        Err(format!(
            "GitHub redirect fallback did not return release tag location (HTTP {status})"
        ))
    }

    pub fn download_text_windows(user_agent: &str, url: &str) -> Result<String, String> {
        let (host, path) = split_https_url(url)?;
        let full_path = format!("/{path}");
        let (status, bytes, _) =
            fetch_https_raw(user_agent, host, "GET", &full_path, false, true, &mut |_, _| {})?;
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status} downloading {url}"));
        }
        String::from_utf8(bytes).map_err(|e| format!("invalid UTF-8 from {url}: {e}"))
    }

    pub fn download_file_windows(
        user_agent: &str,
        url: &str,
        dest: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String> {
        let (host, path) = split_https_url(url)?;
        let full_path = format!("/{path}");
        let mut out_file = fs::File::create(dest)
            .map_err(|e| format!("failed to create {}: {e}", dest.display()))?;
        let mut write_err: Option<String> = None;

        let ua_w: Vec<u16> = format!("{user_agent}\0").encode_utf16().collect();
        let host_w: Vec<u16> = format!("{host}\0").encode_utf16().collect();
        let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();
        let path_w: Vec<u16> = format!("{full_path}\0").encode_utf16().collect();

        unsafe {
            let session = WinHttpOpen(
                PCWSTR(ua_w.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                None,
                0,
            );
            if session.is_null() {
                return Err("WinHttpOpen failed".to_string());
            }
            let _session_guard = HandleGuard(session);
            let _ = WinHttpSetTimeouts(session, 8000, 8000, 15000, 120000);

            let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), 443, 0);
            if connect.is_null() {
                return Err("WinHttpConnect failed".to_string());
            }
            let _connect_guard = HandleGuard(connect);

            let req = WinHttpOpenRequest(
                connect,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                None,
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if req.is_null() {
                return Err("WinHttpOpenRequest failed".to_string());
            }
            let _req_guard = HandleGuard(req);

            let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
            let _ = WinHttpSetOption(Some(req), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));

            WinHttpSendRequest(req, None, None, 0, 0, 0)
                .map_err(|e| format!("WinHttpSendRequest failed: {e}"))?;
            WinHttpReceiveResponse(req, std::ptr::null_mut())
                .map_err(|e| format!("WinHttpReceiveResponse failed: {e}"))?;

            let status = query_status_code(req)?;
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status} downloading {url}"));
            }

            let total_bytes: u64 = query_header_string(req, WINHTTP_QUERY_CONTENT_LENGTH)
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            let mut downloaded: u64 = 0;

            loop {
                let mut avail: u32 = 0;
                WinHttpQueryDataAvailable(req, &mut avail)
                    .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
                if avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail.min(65536) as usize];
                let mut read: u32 = 0;
                WinHttpReadData(req, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read)
                    .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
                if read == 0 {
                    break;
                }
                if let Err(e) = out_file.write_all(&chunk[..read as usize]) {
                    write_err = Some(format!("failed writing {}: {e}", dest.display()));
                    break;
                }
                downloaded = downloaded.saturating_add(read as u64);
                progress(downloaded, total_bytes);
            }
        }
        if let Some(e) = write_err {
            return Err(e);
        }
        out_file
            .flush()
            .map_err(|e| format!("failed flushing {}: {e}", dest.display()))?;
        Ok(())
    }

    fn fetch_https_raw(
        user_agent: &str,
        host: &str,
        verb: &str,
        path: &str,
        accept_github_json: bool,
        follow_redirects: bool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(u32, Vec<u8>, Option<String>), String> {
        let ua_w: Vec<u16> = format!("{user_agent}\0").encode_utf16().collect();
        let host_w: Vec<u16> = format!("{host}\0").encode_utf16().collect();
        let verb_w: Vec<u16> = format!("{verb}\0").encode_utf16().collect();
        let path_w: Vec<u16> = format!("{path}\0").encode_utf16().collect();
        let headers_w: Vec<u16> = "Accept: application/vnd.github+json\r\n\0"
            .encode_utf16()
            .collect();

        unsafe {
            let session = WinHttpOpen(
                PCWSTR(ua_w.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                None,
                0,
            );
            if session.is_null() {
                return Err("WinHttpOpen failed".to_string());
            }
            let _session_guard = HandleGuard(session);
            let _ = WinHttpSetTimeouts(session, 5000, 5000, 10000, 15000);

            let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), 443, 0);
            if connect.is_null() {
                return Err("WinHttpConnect failed".to_string());
            }
            let _connect_guard = HandleGuard(connect);

            let req = WinHttpOpenRequest(
                connect,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                None,
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if req.is_null() {
                return Err("WinHttpOpenRequest failed".to_string());
            }
            let _req_guard = HandleGuard(req);

            if !follow_redirects {
                let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
                let _ = WinHttpSetOption(Some(req), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));
            }

            if accept_github_json {
                WinHttpAddRequestHeaders(
                    req,
                    &headers_w[..headers_w.len() - 1],
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                )
                .map_err(|e| format!("WinHttpAddRequestHeaders failed: {e}"))?;
            }

            WinHttpSendRequest(req, None, None, 0, 0, 0)
                .map_err(|e| format!("WinHttpSendRequest failed: {e}"))?;
            WinHttpReceiveResponse(req, std::ptr::null_mut())
                .map_err(|e| format!("WinHttpReceiveResponse failed: {e}"))?;

            let status_code = query_status_code(req)?;
            let location = query_header_string(req, WINHTTP_QUERY_LOCATION);

            let mut body = Vec::new();
            if verb != "HEAD" {
                let total: u64 = query_header_string(req, WINHTTP_QUERY_CONTENT_LENGTH)
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                loop {
                    let mut avail: u32 = 0;
                    WinHttpQueryDataAvailable(req, &mut avail)
                        .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
                    if avail == 0 {
                        break;
                    }
                    let chunk_len = avail.min(65536) as usize;
                    let old_len = body.len();
                    body.resize(old_len + chunk_len, 0);
                    let mut read: u32 = 0;
                    WinHttpReadData(
                        req,
                        body[old_len..].as_mut_ptr().cast(),
                        chunk_len as u32,
                        &mut read,
                    )
                    .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
                    body.truncate(old_len + read as usize);
                    progress(body.len() as u64, total);
                    if read == 0 {
                        break;
                    }
                }
            }

            Ok((status_code, body, location))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parse_and_ordering() {
        assert!(SemVer::parse("v0.2.0").unwrap() > SemVer::parse("0.1.0").unwrap());
        assert!(SemVer::parse("v0.10.0").unwrap() > SemVer::parse("v0.2.9").unwrap());
        assert!(SemVer::parse("1.0.0").unwrap() > SemVer::parse("1.0.0-rc.1").unwrap());
        assert!(SemVer::parse("1.0.0-beta.10").unwrap() > SemVer::parse("1.0.0-beta.2").unwrap());
        assert_eq!(
            SemVer::parse("v0.2.0+build123").unwrap(),
            SemVer::parse("0.2.0").unwrap()
        );
        assert!(SemVer::parse("invalid").is_none());
    }

    #[test]
    fn evaluates_github_release_array_ignoring_prereleases_and_drafts() {
        let json = r#"[
          {
            "tag_name": "v0.3.0-rc.1",
            "html_url": "https://github.com/setareee1/autocaps/releases/tag/v0.3.0-rc.1",
            "prerelease": true,
            "draft": false
          },
          {
            "tag_name": "v0.2.5",
            "html_url": "https://github.com/setareee1/autocaps/releases/tag/v0.2.5",
            "prerelease": false,
            "draft": true
          },
          {
            "tag_name": "v0.2.1",
            "html_url": "https://github.com/setareee1/autocaps/releases/tag/v0.2.1",
            "prerelease": false,
            "draft": false
          }
        ]"#;

        let res = evaluate_releases_json("0.2.0", "", json).unwrap();
        assert!(res.update_available);
        assert!(!res.skipped);
        assert_eq!(res.latest_version, "0.2.1");
        assert_eq!(
            res.release_url,
            "https://github.com/setareee1/autocaps/releases/tag/v0.2.1"
        );
    }

    #[test]
    fn respects_skipped_version_and_sanitizes_untrusted_url() {
        let json = r#"{
          "tag_name": "v0.2.1",
          "html_url": "https://evil.example.com/phishing",
          "prerelease": false,
          "draft": false
        }"#;

        let res = evaluate_releases_json("0.2.0", "v0.2.1", json).unwrap();
        assert!(res.update_available);
        assert!(res.skipped);
        assert_eq!(res.release_url, OFFICIAL_RELEASES_PAGE);
    }

    #[test]
    fn falls_back_to_redirect_on_http_403_and_429_and_caches_rate_limit_backoff() {
        let mut cache = UpdateCache::default();
        let mut api_calls = 0usize;
        let mut redir_calls = 0usize;

        // 1. API returns HTTP 403 -> automatically falls back to /releases/latest redirect -> succeeds!
        let out = resolve_update_check(
            "0.2.1",
            "",
            true,
            false,
            1_000,
            &mut cache,
            || {
                api_calls += 1;
                ApiFetchOutcome::RateLimited {
                    status: 403,
                    detail: "API rate limit exceeded".to_string(),
                }
            },
            || {
                redir_calls += 1;
                Ok("https://github.com/setareee1/autocaps/releases/tag/v0.2.2".to_string())
            },
        )
        .expect("redirect fallback should succeed on 403");

        assert_eq!(api_calls, 1);
        assert_eq!(redir_calls, 1);
        assert_eq!(out.source, "redirect_fallback");
        assert!(!out.from_cache);
        assert!(out.result.update_available);
        assert_eq!(out.result.latest_version, "0.2.2");
        assert!(cache.api_rate_limited_until_unix > 1_000);

        // 2. Rapid repeated manual check within cooldown returns cached result with 0 network calls!
        let cached_out = resolve_update_check(
            "0.2.1",
            "",
            true,
            false,
            1_010,
            &mut cache,
            || {
                api_calls += 1;
                ApiFetchOutcome::Error("should not be called".into())
            },
            || {
                redir_calls += 1;
                Err("should not be called".into())
            },
        )
        .expect("cache should serve cooldown hit");
        assert!(cached_out.from_cache);
        assert_eq!(cached_out.source, "cache");
        assert_eq!(api_calls, 1);
        assert_eq!(redir_calls, 1);

        // 3. Forced check (bypass_cache=true) during 15m backoff skips api.github.com completely and uses redirect!
        let forced_out = resolve_update_check(
            "0.2.1",
            "",
            true,
            true,
            1_200,
            &mut cache,
            || {
                api_calls += 1;
                ApiFetchOutcome::Error("should skip api while backed off".into())
            },
            || {
                redir_calls += 1;
                Ok("https://github.com/setareee1/autocaps/releases/tag/v0.2.3".to_string())
            },
        )
        .expect("redirect fallback should run during backoff");
        assert_eq!(api_calls, 1, "api.github.com must stay skipped during backoff");
        assert_eq!(redir_calls, 2);
        assert_eq!(forced_out.result.latest_version, "0.2.3");

        // 4. HTTP 429 triggers identical fallback & backoff after backoff window expires
        let mut cache429 = UpdateCache::default();
        let out429 = resolve_update_check(
            "0.2.1",
            "",
            false,
            false,
            2_000,
            &mut cache429,
            || ApiFetchOutcome::RateLimited {
                status: 429,
                detail: "too many requests".into(),
            },
            || Ok("https://github.com/setareee1/autocaps/releases/tag/v0.2.2".to_string()),
        )
        .expect("429 should fall back cleanly");
        assert_eq!(out429.source, "redirect_fallback");
        assert_eq!(cache429.api_rate_limited_until_unix, 2_000 + API_RATE_LIMIT_BACKOFF_SECS);
    }

    #[test]
    fn reports_error_when_both_api_and_redirect_fail() {
        let mut cache = UpdateCache::default();
        let err = resolve_update_check(
            "0.2.1",
            "",
            true,
            true,
            5_000,
            &mut cache,
            || ApiFetchOutcome::Error("DNS resolution failed".into()),
            || Err("Connection timed out".into()),
        )
        .expect_err("offline failure should return error");
        assert!(err.contains("DNS resolution failed"));
        assert!(err.contains("Connection timed out"));
    }

    #[test]
    fn sha256_and_checksums_verification_work_against_nist_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let dir = std::env::temp_dir().join(format!("autocaps-sha-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("AutoCaps-Setup-x64.exe");
        fs::write(&file, b"abc").unwrap();

        let sums = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  autocaps-0.2.2-1-x86_64.pkg.tar.zst\n\
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  AutoCaps-Setup-x64.exe\n";

        let verified = verify_file_sha256(&file, sums, "AutoCaps-Setup-x64.exe").unwrap();
        assert_eq!(
            verified,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        fs::write(&file, b"tampered").unwrap();
        assert!(verify_file_sha256(&file, sums, "AutoCaps-Setup-x64.exe").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
