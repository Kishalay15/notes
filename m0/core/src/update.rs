//! Finding a newer release, checking its download, and when to ask about it again.
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

const DOWNLOADS: &str = "https://github.com/Kishalay15/notes/releases/download/";
const ASK_AGAIN: u64 = 3 * 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// The newest release above `current` with a file for this system. `releases` is GitHub's JSON list.
/// Betas are only offered to people already using one.
pub fn find(releases: &str, current: &str, ending: &str) -> Option<Update> {
    let releases: Vec<serde_json::Value> = serde_json::from_str(releases).ok()?;
    let current = order(current)?;
    let usable = releases.iter().filter_map(|release| {
        let version = release["tag_name"].as_str()?.strip_prefix('v')?;
        let order = order(version).filter(|o| *o > current && release["draft"] == false)?;
        if current[3] == u32::MAX && order[3] != u32::MAX {
            return None;
        }
        let mut files = release["assets"].as_array()?.iter();
        let file = files.find(|f| f["name"].as_str().is_some_and(|n| n.ends_with(ending)))?;
        let sha256 = file["digest"].as_str()?.strip_prefix("sha256:")?;
        let url = file["browser_download_url"].as_str()?;
        let size = file["size"].as_u64().filter(|size| *size > 0)?;
        let update = Update {
            version: version.into(),
            url: url.into(),
            size,
            sha256: sha256.to_lowercase(),
        };
        (sha256.len() == 64 && url.starts_with(DOWNLOADS)).then_some((order, update))
    });
    usable
        .max_by_key(|(order, _)| *order)
        .map(|(_, update)| update)
}

/// `0.1.0-beta.4` as numbers that compare. A finished version comes after its betas.
fn order(version: &str) -> Option<[u32; 4]> {
    let (numbers, beta) = match version.split_once("-beta.") {
        Some((numbers, beta)) => (numbers, beta.parse().ok()?),
        None => (version, u32::MAX),
    };
    let mut parts = numbers.split('.').map(|n| n.parse().ok());
    let order = [parts.next()??, parts.next()??, parts.next()??, beta];
    parts.next().is_none().then_some(order)
}

/// Whether the download is complete and unchanged.
pub fn verify(file: &Path, update: &Update) -> Result<(), String> {
    let mut hash = Sha256::new();
    let size = fs::File::open(file)
        .and_then(|mut file| io::copy(&mut file, &mut hash))
        .map_err(|e| format!("The download could not be read: {e}"))?;
    let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != update.size || sum != update.sha256 {
        return Err("The download was incomplete or damaged.".into());
    }
    Ok(())
}

/// Whether to show the popup by itself. `now` is in Unix seconds.
pub fn should_ask(later: &Path, version: &str, now: u64) -> bool {
    let saved = fs::read_to_string(later).unwrap_or_default();
    let asked = saved.trim().split_once(' ').filter(|(v, _)| *v == version);
    let asked: Option<u64> = asked.and_then(|(_, at)| at.parse().ok());
    asked
        .and_then(|at| now.checked_sub(at))
        .is_none_or(|passed| passed >= ASK_AGAIN)
}

/// Remembers "Not now" for this version.
pub fn ask_later(later: &Path, version: &str, now: u64) -> io::Result<()> {
    later.parent().map_or(Ok(()), fs::create_dir_all)?;
    fs::write(later, format!("{version} {now}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> serde_json::Value {
        serde_json::json!({"tag_name": format!("v{version}"), "draft": false, "assets": [{
            "name": format!("Notey-{version}.apk"), "size": 3,
            "digest": format!("sha256:{}", "ab".repeat(32)),
            "browser_download_url": format!("{DOWNLOADS}v{version}/Notey-{version}.apk"),
        }]})
    }

    fn found(releases: &[serde_json::Value], current: &str) -> Option<String> {
        let json = serde_json::to_string(releases).unwrap();
        find(&json, current, ".apk").map(|u| u.version)
    }

    #[test]
    fn newest_release_wins() {
        let list = ["0.1.0-beta.9", "0.1.0-beta.10", "0.1.0-beta.2"].map(release);
        assert_eq!(found(&list, "0.1.0-beta.4").unwrap(), "0.1.0-beta.10");
        assert_eq!(found(&list, "0.1.0-beta.10"), None);
        assert_eq!(found(&list, "0.1.0"), None);
        assert_eq!(
            found(&[release("0.1.0")], "0.1.0-beta.10").unwrap(),
            "0.1.0"
        );
        assert_eq!(found(&[release("0.10.0")], "0.9.1").unwrap(), "0.10.0");

        // Betas are only for people already using one.
        let mixed = ["0.2.0-beta.1", "0.1.1"].map(release);
        assert_eq!(found(&mixed, "0.1.0").unwrap(), "0.1.1");
        assert_eq!(found(&mixed[..1], "0.1.0"), None);
        assert_eq!(found(&mixed, "0.1.0-beta.5").unwrap(), "0.2.0-beta.1");

        let json = serde_json::to_string(&list).unwrap();
        assert_eq!(find(&json, "0.1.0-beta.4", "-windows-x64.exe"), None);
        assert_eq!(find("not json", "0.1.0", ".apk"), None);
        assert_eq!(find("{\"message\":\"rate limit\"}", "0.1.0", ".apk"), None);

        // A release that cannot be used does not hide an older one that can.
        for (field, bad) in [
            ("digest", serde_json::Value::Null),
            ("digest", "sha256:12".into()),
            (
                "browser_download_url",
                "https://example.com/Notey.apk".into(),
            ),
            ("size", 0.into()),
        ] {
            let mut broken = release("0.3.0");
            broken["assets"][0][field] = bad;
            assert_eq!(
                found(&[broken, release("0.2.0")], "0.1.0").unwrap(),
                "0.2.0"
            );
        }
        let mut draft = release("0.3.0");
        draft["draft"] = true.into();
        assert_eq!(found(&[draft, release("nightly")], "0.1.0"), None);
    }

    #[test]
    fn not_now_lasts_three_days() {
        let folder = tempfile::tempdir().unwrap();
        let later = folder.path().join("new folder/later");
        assert!(should_ask(&later, "0.2.0", 1_000_000));
        ask_later(&later, "0.2.0", 1_000_000).unwrap();
        assert!(!should_ask(&later, "0.2.0", 1_000_000));
        assert!(!should_ask(&later, "0.2.0", 1_000_000 + ASK_AGAIN - 1));
        assert!(should_ask(&later, "0.2.0", 1_000_000 + ASK_AGAIN));
        assert!(should_ask(&later, "0.3.0", 1_000_000));
        // A clock set back must not silence it for years.
        assert!(should_ask(&later, "0.2.0", 5));
        for damaged in ["", "0.2.0", "0.2.0 soon", "0.2.0 99999999999999999999999"] {
            fs::write(&later, damaged).unwrap();
            assert!(should_ask(&later, "0.2.0", 1_000_000));
        }
    }

    #[test]
    fn damaged_downloads_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("download");
        let update = Update {
            version: "0.2.0".into(),
            url: String::new(),
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        assert!(verify(&file, &update).is_err());
        for (bytes, good) in [
            ("abc", true),
            ("ab", false),
            ("abd", false),
            ("abcd", false),
        ] {
            fs::write(&file, bytes).unwrap();
            assert_eq!(verify(&file, &update).is_ok(), good, "{bytes}");
        }
    }
}
