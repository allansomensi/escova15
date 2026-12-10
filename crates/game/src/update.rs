//! "A new version is out": builds outside the Microsoft Store (which updates the game by
//! itself) ask GitHub for the latest release, at most every few hours, on a background
//! thread, and the home screen offers to open its download page.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Where releases are published (`release.yml` tags them `v<version>`).
const HOST: &str = "api.github.com";
const PATH: &str = "/repos/allansomensi/escova15/releases/latest";
/// The releases page, if the API answer has no link.
pub const RELEASES_PAGE: &str = "https://github.com/allansomensi/escova15/releases/latest";
/// Seconds between two checks.
const EVERY: u64 = 6 * 3600;

/// What the last check found, kept in the save.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Unix time of the last successful check.
    pub checked: u64,
    /// Latest released version ("0.1.3"), empty when unknown.
    pub latest: String,
    /// Its download page.
    pub url: String,
    /// The version whose notice the player already saw (not offered again).
    pub seen: String,
}

impl Updates {
    /// The newer version to offer, if any: (version, page).
    pub fn newer(&self) -> Option<(&str, &str)> {
        let url = if self.url.starts_with("https://") { self.url.as_str() } else { RELEASES_PAGE };
        is_newer(&self.latest, crate::app::version()).then_some((self.latest.as_str(), url))
    }
}

/// A check running in the background.
pub struct Checker {
    rx: Option<Receiver<Option<(String, String)>>>,
}

impl Checker {
    /// Starts a check if this build updates itself through us and the last one is old.
    pub fn start(u: &Updates, now: u64) -> Checker {
        if !enabled() || now.saturating_sub(u.checked) < EVERY {
            return Checker { rx: None };
        }
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            let _ = tx.send(latest_release().ok());
        });
        Checker { rx: spawned.ok().map(|_| rx) }
    }

    /// Stores the answer once it arrives. Returns true when the save changed.
    pub fn poll(&mut self, u: &mut Updates, now: u64) -> bool {
        let Some(rx) = &self.rx else { return false };
        match rx.try_recv() {
            Ok(found) => {
                self.rx = None;
                if let Some((version, url)) = found {
                    u.checked = now;
                    u.latest = version;
                    u.url = url;
                    return true;
                }
                false
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                false
            }
        }
    }
}

/// Off in Store packages (the Store updates them), on Android (Google Play does), in debug
/// builds and with `ESCOVA_NO_UPDATE_CHECK`.
fn enabled() -> bool {
    !cfg!(debug_assertions) && !cfg!(target_os = "android") && std::env::var_os("ESCOVA_NO_UPDATE_CHECK").is_none() && !packaged()
}

/// Opens where this copy of the game is updated: its page on Google Play (Android), the
/// releases page elsewhere.
pub fn open_update_page() {
    #[cfg(target_os = "android")]
    crate::android::open_store_page();
    #[cfg(not(target_os = "android"))]
    open_url(RELEASES_PAGE);
}

/// Whether the game runs from an MSIX package (the Microsoft Store build).
#[cfg(windows)]
fn packaged() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
    }
    const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
    let mut len = 0u32;
    // ERROR_INSUFFICIENT_BUFFER with a package, APPMODEL_ERROR_NO_PACKAGE without one
    unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) != APPMODEL_ERROR_NO_PACKAGE }
}

#[cfg(not(windows))]
fn packaged() -> bool {
    false
}

/// Whether `a` is a later version than `b` ("v0.1.10" > "0.1.9"). Unreadable means no.
pub fn is_newer(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let v = v.trim().trim_start_matches('v');
        // a pre-release or build suffix ("1.2.0-beta") is not offered
        if v.is_empty() || v.contains(['-', '+']) {
            return None;
        }
        v.split('.').map(|p| p.parse().ok()).collect()
    }
    match (parts(a), parts(b)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        _ => false,
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Asks GitHub for the latest release: (version, page).
fn latest_release() -> Result<(String, String), String> {
    let body = https_get(HOST, PATH)?;
    parse_release(&body)
}

fn parse_release(body: &str) -> Result<(String, String), String> {
    let r: Release = serde_json::from_str(body).map_err(|e| format!("release: {e}"))?;
    if r.draft || r.prerelease {
        return Err("not a final release".into());
    }
    let version = r.tag_name.trim().trim_start_matches('v').to_string();
    Ok((version, r.html_url))
}

/// A small HTTPS GET (HTTP/1.0, so the body comes whole), returning the body of a 200.
fn https_get(host: &str, path: &str) -> Result<String, String> {
    let addr = (host, 443).to_socket_addrs().map_err(|e| format!("resolve: {e}"))?.next().ok_or("no address")?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| format!("connect: {e}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(15))).ok();
    tcp.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    // ring is the only crypto provider built in, so it is the default one
    let cfg = rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| format!("name: {e}"))?;
    let conn = rustls::ClientConnection::new(Arc::new(cfg), name).map_err(|e| format!("tls: {e}"))?;
    let mut s = rustls::StreamOwned::new(conn, tcp);
    // GitHub asks API clients for a User-Agent; a generic one, nothing about the player
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: Escova15-update-check\r\nAccept: application/vnd.github+json\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| format!("send: {e}"))?;
    let mut raw = vec![];
    // a peer that closes without a TLS close_notify still sent the whole HTTP/1.0 answer
    match s.take(1 << 20).read_to_end(&mut raw) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !raw.is_empty() => {}
        Err(e) => return Err(format!("read: {e}")),
    }
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("no header")?;
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "200" {
        return Err(format!("status {status}"));
    }
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return dechunk(body).ok_or_else(|| "bad chunked body".to_string());
    }
    Ok(body.to_string())
}

/// Joins a chunked body (in case a server answers HTTP/1.0 with chunks anyway).
fn dechunk(mut body: &str) -> Option<String> {
    let mut out = String::new();
    loop {
        let (size, rest) = body.split_once("\r\n")?;
        let n = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        if n == 0 {
            return Some(out);
        }
        out.push_str(rest.get(..n)?);
        body = rest.get(n..)?.strip_prefix("\r\n")?;
    }
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(target_os = "android")]
    crate::android::open_url(url);
    #[cfg(not(target_os = "android"))]
    {
        #[cfg(windows)]
        let r = std::process::Command::new("explorer").arg(url).spawn();
        #[cfg(target_os = "macos")]
        let r = std::process::Command::new("open").arg(url).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let r = std::process::Command::new("xdg-open").arg(url).spawn();
        if let Err(e) = r {
            eprintln!("open {url}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("v0.1.3", "0.1.2"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.1.2", "0.1.2"));
        assert!(!is_newer("v0.1.2", "0.1.2"));
        assert!(!is_newer("0.1.1", "0.1.2"));
        assert!(!is_newer("0.2.0-beta", "0.1.2"));
        assert!(!is_newer("", "0.1.2"));
        assert!(!is_newer("latest", "0.1.2"));
    }

    #[test]
    fn release_answer_is_read() {
        let body = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/allansomensi/escova15/releases/tag/v0.2.0","draft":false,"prerelease":false,"assets":[]}"#;
        assert_eq!(parse_release(body).unwrap(), ("0.2.0".to_string(), "https://github.com/allansomensi/escova15/releases/tag/v0.2.0".to_string()));
        assert!(parse_release(r#"{"tag_name":"v0.3.0","prerelease":true}"#).is_err());
        assert!(parse_release("not json").is_err());
        let u = Updates { latest: "99.0.0".into(), url: "javascript:alert(1)".into(), ..Default::default() };
        assert_eq!(u.newer(), Some(("99.0.0", RELEASES_PAGE)));
        assert_eq!(Updates::default().newer(), None);
    }

    #[test]
    fn chunked_bodies_are_joined() {
        assert_eq!(dechunk("4\r\n{\"a\"\r\n3\r\n:1}\r\n0\r\n\r\n").as_deref(), Some("{\"a\":1}"));
        assert_eq!(dechunk("zz\r\n"), None);
    }

    /// Needs the network: `cargo test -p escova15 update -- --ignored`.
    #[test]
    #[ignore]
    fn github_answers() {
        let (v, url) = latest_release().expect("latest release");
        assert!(is_newer(&v, "0.0.0"), "{v}");
        assert!(url.starts_with("https://github.com/"), "{url}");
    }
}
