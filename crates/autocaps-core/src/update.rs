use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;

pub const GITHUB_RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/setareee1/autocaps/releases/latest";
pub const GITHUB_RELEASES_LIST_API: &str =
    "https://api.github.com/repos/setareee1/autocaps/releases?per_page=10";
pub const OFFICIAL_RELEASES_PAGE: &str = "https://github.com/setareee1/autocaps/releases";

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub update_available: bool,
    pub skipped: bool,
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
}
