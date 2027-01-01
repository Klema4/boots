use anyhow::{Context, ensure};
use semver::Version;
use std::time::Duration;

pub const VERSION: &str = match option_env!("BOOTS_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
pub const INTERVAL: Duration = Duration::from_secs(6 * 3600);
const TAG: &str = "https://github.com/Klema4/boots/releases/tag/v";

pub fn stable(value: &str) -> bool {
    Version::parse(value).is_ok_and(|v| v.pre.is_empty() && v.build.is_empty())
}

fn newer(current: &str, location: &str) -> anyhow::Result<Option<String>> {
    let candidate = location
        .strip_prefix(TAG)
        .context("unexpected release URL")?;
    ensure!(stable(candidate), "expected a stable release");
    let latest = Version::parse(candidate)?;
    Ok(latest
        .cmp_precedence(&Version::parse(current)?)
        .is_gt()
        .then(|| candidate.to_owned()))
}

/// Inspect only the redirect. Never follow a remote URL or download an executable here.
pub async fn check() -> anyhow::Result<Option<String>> {
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Boots-Update-Check")
        .build()?
        .head("https://github.com/Klema4/boots/releases/latest")
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response.status().is_redirection(),
        "expected a release redirect"
    );
    newer(
        VERSION,
        response
            .headers()
            .get(reqwest::header::LOCATION)
            .context("missing release URL")?
            .to_str()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_upgrades_only() {
        let check = |tag: &str| newer("0.2.9", &format!("{TAG}{tag}"));
        assert_eq!(check("0.2.10").unwrap().as_deref(), Some("0.2.10"));
        assert!(check("0.2.9").unwrap().is_none());
        assert!(check("0.2.8").unwrap().is_none());
        for tag in ["1.0.0-rc.1", "1.0.0+build", "1.0.0/file", "broken"] {
            assert!(check(tag).is_err());
        }
        assert!(newer("0.2.9", "https://example.com/v1.0.0").is_err());
    }

    /// The server, the desktop app and the phone app are released together.
    #[test]
    fn every_app_has_the_same_version() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for (file, places) in [
            ("mobile/app.json", vec!["/expo/version"]),
            ("mobile/package.json", vec!["/version"]),
            ("mobile/package-lock.json", vec!["/version", "/packages//version"]),
        ] {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            let json: serde_json::Value = serde_json::from_str(&text).unwrap();
            for place in places {
                let version = json.pointer(place).and_then(|it| it.as_str());
                assert_eq!(version, Some(env!("CARGO_PKG_VERSION")), "{file} {place}");
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires GitHub"]
    async fn live_release() {
        println!("Running {VERSION}, update: {:?}", check().await.unwrap());
    }
}
