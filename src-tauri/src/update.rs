use crate::RELEASES_URL;
use reqwest::{header, redirect::Policy, Client};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/eat-bnanana/Osbridge-win/releases/latest";
const TAG_PREFIX: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/tag/");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

#[derive(Serialize, Debug)]
pub struct UpdateResult {
    latest: String,
    available: bool,
}

fn stable_version(tag: &str) -> Option<Version> {
    let tag = tag.trim();
    let v = Version::parse(tag.strip_prefix(['v', 'V']).unwrap_or(tag)).ok()?;
    v.pre.is_empty().then_some(v)
}

fn redirected_version(location: &str) -> Option<Version> {
    stable_version(location.strip_prefix(TAG_PREFIX)?)
}

fn compare(current: &Version, latest: Version) -> UpdateResult {
    UpdateResult {
        available: latest.cmp_precedence(current).is_gt(),
        latest: latest.to_string(),
    }
}

fn client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(7))
        .redirect(Policy::none())
        .user_agent(concat!("Osbridge/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

async fn api_version(http: &Client, api: &str) -> Option<Version> {
    let response = http
        .get(api)
        .header(header::ACCEPT, "application/vnd.github+json")
        .header(header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let release: Release = response.json().await.ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    stable_version(&release.tag_name)
}

async fn latest_version(http: &Client, api: &str, releases: &str) -> Result<Version, String> {
    if let Some(version) = api_version(http, api).await {
        return Ok(version);
    }
    // GitHub's web endpoint redirects to the latest stable tag even if the
    // unauthenticated API quota is exhausted. Never follow an arbitrary URL.
    let response = http
        .head(releases)
        .header(header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status().is_redirection() {
        if let Some(version) = response
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .and_then(redirected_version)
        {
            return Ok(version);
        }
    }
    Err(format!("GitHub HTTP {}", response.status()))
}

pub async fn check() -> Result<UpdateResult, String> {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    let latest = latest_version(&client()?, API, RELEASES_URL).await?;
    Ok(compare(&current, latest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_stable_releases_by_precedence() {
        let current = Version::parse("1.5.2").unwrap();
        for (tag, expected) in [
            ("v1.5.1", false),
            ("1.5.2+build", false),
            ("v1.5.3", true),
            ("V1.5.10", true),
        ] {
            assert_eq!(
                compare(&current, stable_version(tag).unwrap()).available,
                expected
            );
        }
        assert!(stable_version("v1.6.0-beta").is_none());
        assert!(
            redirected_version("https://github.com/other/project/releases/tag/v9.9.9").is_none()
        );
        assert!(redirected_version(&format!("{TAG_PREFIX}v2.0.0/more")).is_none());
    }

    #[test]
    fn api_limit_falls_back_to_official_release_redirect() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        tauri::async_runtime::block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                for (method, response) in [
                    ("GET /api ", "403 Forbidden".to_owned()),
                    (
                        "HEAD /latest ",
                        format!("302 Found\r\nLocation: {TAG_PREFIX}v1.5.3"),
                    ),
                ] {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut lines = BufReader::new(&mut socket).lines();
                    assert!(lines
                        .next_line()
                        .await
                        .unwrap()
                        .unwrap()
                        .starts_with(method));
                    while !lines.next_line().await.unwrap().unwrap().is_empty() {}
                    socket.write_all(format!("HTTP/1.1 {response}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").as_bytes()).await.unwrap();
                }
            });
            let http = Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap();
            let actual = latest_version(&http, &format!("{base}/api"), &format!("{base}/latest"))
                .await
                .unwrap();
            assert_eq!(actual, Version::new(1, 5, 3));
            server.await.unwrap();
        });
    }

    #[test]
    #[ignore = "queries the public GitHub release"]
    fn live_github_check() {
        tauri::async_runtime::block_on(async {
            let http = client().unwrap();
            println!("API: {:?}", api_version(&http, API).await);
            println!("Check: {:?}", check().await.unwrap());
        });
    }
}
