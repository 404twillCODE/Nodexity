//! Web requests. Every request says who is asking, as the Modrinth and Mojang rules ask.
use crate::hash::{Expected, Hasher};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub type Result<T> = std::result::Result<T, String>;

pub const USER_AGENT: &str = concat!(
    "404twillCODE/Nodexity-Launcher/", env!("CARGO_PKG_VERSION"), " (https://github.com/404twillCODE/Nodexity)"
);
pub const STOPPED: &str = "Stopped";

fn build(status_as_error: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .http_status_as_error(status_as_error)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(600)))
        .build()
        .into()
}

/// Errors on 4xx and 5xx.
pub fn agent() -> ureq::Agent {
    build(true)
}

/// Gives back the status and body even for 4xx, which sign-in uses to tell "wait" from "failed".
pub fn lenient_agent() -> ureq::Agent {
    build(false)
}

fn read_text(mut response: ureq::http::Response<ureq::Body>, limit: u64) -> Result<String> {
    response.body_mut().with_config().limit(limit).read_to_string().map_err(|e| e.to_string())
}

pub fn get_text(url: &str) -> Result<String> {
    https_only(url)?;
    let response = agent().get(url).call().map_err(|e| format!("Request failed: {e}"))?;
    read_text(response, 64 << 20)
}

pub fn get_json(url: &str) -> Result<Value> {
    let text = get_text(url)?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid reply from {}: {e}", host_of(url)))
}

pub fn get_json_bearer(url: &str, token: &str) -> Result<(u16, Value)> {
    https_only(url)?;
    let response = lenient_agent().get(url).header("Authorization", &format!("Bearer {token}")).call()
        .map_err(|e| format!("Request failed: {e}"))?;
    let status = response.status().as_u16();
    let text = read_text(response, 16 << 20)?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// POST JSON; the reply is returned with its status, even when it is an error status.
pub fn post_json(url: &str, body: &Value) -> Result<(u16, Value)> {
    https_only(url)?;
    let response = lenient_agent().post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("Request failed: {e}"))?;
    let status = response.status().as_u16();
    let text = read_text(response, 16 << 20)?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// POST a form (`application/x-www-form-urlencoded`), as the Microsoft sign-in asks.
pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Result<(u16, Value)> {
    https_only(url)?;
    let body = fields.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&");
    let response = lenient_agent().post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .send(body)
        .map_err(|e| format!("Request failed: {e}"))?;
    let status = response.status().as_u16();
    let text = read_text(response, 16 << 20)?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// Percent-encoding for query strings and forms.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn https_only(url: &str) -> Result<()> {
    if url.starts_with("https://") {
        Ok(())
    } else {
        Err(format!("Refusing a non-HTTPS address: {url}"))
    }
}

pub fn host_of(url: &str) -> &str {
    url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("")
}

/// Downloads to a `.part` file and keeps it only when the hash (when known) matches.
/// `counter` is told the bytes as they arrive.
pub fn download(url: &str, target: &Path, expected: Option<&Expected>, stop: &AtomicBool, counter: &dyn Fn(u64)) -> Result<PathBuf> {
    https_only(url)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = (|| -> Result<()> {
        let mut response = agent().get(url).call().map_err(|e| format!("Download failed ({}): {e}", host_of(url)))?;
        let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut reader = response.body_mut().as_reader();
        let mut hasher = expected.map(|e| Hasher::new(e.algo));
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(STOPPED.into());
            }
            let n = reader.read(&mut buffer).map_err(|e| format!("Download failed: {e}"))?;
            if n == 0 {
                break;
            }
            if let Some(h) = hasher.as_mut() {
                h.update(&buffer[..n]);
            }
            out.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            counter(n as u64);
        }
        out.flush().map_err(|e| e.to_string())?;
        drop(out);
        if let (Some(h), Some(e)) = (hasher, expected) {
            if !e.matches(&h.finish()) {
                return Err(format!("The file from {} did not match its checksum and was thrown away", host_of(url)));
            }
        }
        fs::rename(&part, target).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    Ok(target.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_reads_hosts() {
        assert_eq!(encode("a b&c=é"), "a%20b%26c%3D%C3%A9");
        assert_eq!(host_of("https://cdn.modrinth.com/data/x/y.jar?z=1"), "cdn.modrinth.com");
        assert_eq!(host_of("https://user@evil.com/x"), "evil.com");
        assert!(https_only("http://x").is_err());
    }
}
