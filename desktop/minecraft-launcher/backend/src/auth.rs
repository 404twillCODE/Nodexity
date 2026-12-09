//! Signing in to Minecraft: Microsoft device code → Xbox Live → XSTS → Minecraft services, then a
//! check that the account owns the game. There is no offline mode and no way around the ownership
//! check. Tokens are never written to a log, and only the Microsoft refresh token is kept (encrypted,
//! see `vault`); the game's short-lived access token lives in memory.
//!
//! The Azure application (client) id comes from the settings file (`azureClientId`) or the
//! `NODEXITY_AZURE_CLIENT_ID` variable. Nodexity ships none: whoever builds it registers their own.
use crate::http;
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;

const DEVICE_CODE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";
pub const SCOPE: &str = "XboxLive.signin offline_access";
pub const NO_CLIENT_ID: &str = "No Azure application id is set. Register your own at portal.azure.com (see LAUNCHER-INTEGRATION.md) and put it in the launcher settings.";

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

pub fn parse_device_code(status: u16, v: &Value) -> Result<DeviceCode> {
    if status != 200 {
        return Err(describe_oauth_error(v, "Microsoft would not start a sign-in"));
    }
    Ok(DeviceCode {
        device_code: v["device_code"].as_str().ok_or("Microsoft's reply had no device code")?.into(),
        user_code: v["user_code"].as_str().ok_or("Microsoft's reply had no user code")?.into(),
        verification_uri: v["verification_uri"].as_str().unwrap_or("https://microsoft.com/link").into(),
        expires_in: v["expires_in"].as_u64().unwrap_or(900),
        interval: v["interval"].as_u64().unwrap_or(5).clamp(1, 30),
    })
}

fn describe_oauth_error(v: &Value, fallback: &str) -> String {
    match v["error"].as_str() {
        Some("invalid_client") | Some("unauthorized_client") => {
            "Microsoft does not accept this application id. It must be an Azure app that allows personal accounts and public client flows.".into()
        }
        Some("invalid_grant") => "The saved sign-in has expired. Sign in again.".into(),
        Some(other) => format!("{fallback} ({other})"),
        None => fallback.into(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenPoll {
    Pending,
    SlowDown,
    Done { access: String, refresh: String },
    Failed(String),
}

pub fn parse_token_reply(status: u16, v: &Value) -> TokenPoll {
    if status == 200 {
        return match (v["access_token"].as_str(), v["refresh_token"].as_str()) {
            (Some(a), Some(r)) => TokenPoll::Done { access: a.into(), refresh: r.into() },
            _ => TokenPoll::Failed("Microsoft's reply had no tokens".into()),
        };
    }
    match v["error"].as_str() {
        Some("authorization_pending") => TokenPoll::Pending,
        Some("slow_down") => TokenPoll::SlowDown,
        Some("authorization_declined") | Some("access_denied") => TokenPoll::Failed("The sign-in was declined".into()),
        Some("expired_token") | Some("bad_verification_code") => TokenPoll::Failed("The code expired. Start the sign-in again.".into()),
        _ => TokenPoll::Failed(describe_oauth_error(v, "Microsoft sign-in failed")),
    }
}

pub fn device_code_start(client_id: &str) -> Result<DeviceCode> {
    if client_id.trim().is_empty() {
        return Err(NO_CLIENT_ID.into());
    }
    let (status, v) = http::post_form(DEVICE_CODE, &[("client_id", client_id), ("scope", SCOPE)])?;
    parse_device_code(status, &v)
}

/// Waits for the person to finish on microsoft.com/link. Gives up when `stop` is set or the code expires.
pub fn device_code_wait(client_id: &str, code: &DeviceCode, stop: &AtomicBool) -> Result<(String, String)> {
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    let mut interval = code.interval;
    loop {
        // Sleep in small steps so that stopping is quick.
        let wake = Instant::now() + Duration::from_secs(interval);
        while Instant::now() < wake {
            if stop.load(Ordering::Relaxed) {
                return Err(http::STOPPED.into());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if Instant::now() > deadline {
            return Err("The code expired. Start the sign-in again.".into());
        }
        let (status, v) = http::post_form(TOKEN, &[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id),
            ("device_code", &code.device_code),
        ])?;
        match parse_token_reply(status, &v) {
            TokenPoll::Pending => {}
            TokenPoll::SlowDown => interval += 5,
            TokenPoll::Done { access, refresh } => return Ok((access, refresh)),
            TokenPoll::Failed(e) => return Err(e),
        }
    }
}

/// New Microsoft tokens from a saved refresh token.
pub fn refresh(client_id: &str, refresh_token: &str) -> Result<(String, String)> {
    let (status, v) = http::post_form(TOKEN, &[
        ("grant_type", "refresh_token"), ("client_id", client_id), ("refresh_token", refresh_token), ("scope", SCOPE),
    ])?;
    match parse_token_reply(status, &v) {
        TokenPoll::Done { access, refresh } => Ok((access, refresh)),
        TokenPoll::Failed(e) => Err(e),
        _ => Err("Microsoft did not give new tokens".into()),
    }
}

/// Xbox Live user token and the user hash.
pub fn xbox_login(ms_access: &str) -> Result<(String, String)> {
    let (status, v) = http::post_json(XBL, &json!({
        "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}") },
        "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT",
    }))?;
    if status != 200 {
        return Err(format!("Xbox Live would not sign in (status {status})"));
    }
    let token = v["Token"].as_str().ok_or("Xbox Live's reply had no token")?.to_string();
    let hash = v["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or("Xbox Live's reply had no user hash")?.to_string();
    Ok((token, hash))
}

/// What a failed XSTS check means for a person.
pub fn xsts_error_message(code: u64) -> String {
    match code {
        2148916233 => "This Microsoft account has no Xbox profile yet. Sign in once at xbox.com to create one, then try again.".into(),
        2148916235 => "Xbox Live is not available in the country this account is in.".into(),
        2148916236 | 2148916237 => "This account needs adult verification on the Xbox site before it can sign in.".into(),
        2148916238 => "This is a child account. An adult must add it to a Microsoft family group first.".into(),
        other => format!("Xbox Live refused the sign-in (error {other})."),
    }
}

pub fn xsts_authorize(xbl_token: &str) -> Result<(String, String)> {
    let (status, v) = http::post_json(XSTS, &json!({
        "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
        "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT",
    }))?;
    if status != 200 {
        return Err(v["XErr"].as_u64().map_or_else(|| format!("Xbox Live would not authorise the game (status {status})"), xsts_error_message));
    }
    let token = v["Token"].as_str().ok_or("Xbox Live's reply had no token")?.to_string();
    let hash = v["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or("Xbox Live's reply had no user hash")?.to_string();
    Ok((token, hash))
}

/// What the Minecraft login said, in words for a person.
pub fn login_error_message(status: u16, v: &Value) -> String {
    if v["error"].as_str() == Some("INVALID_REGISTRATION") || v["errorMessage"].as_str().is_some_and(|m| m.contains("Invalid app registration")) {
        return "Minecraft services do not accept this Azure application yet. New applications must be approved by Mojang first (https://aka.ms/AppRegInfo). Ask them to approve it, then try again.".into();
    }
    format!("Minecraft would not sign in (status {status})")
}

/// Returns the Minecraft access token and how long it lasts, in seconds.
pub fn minecraft_login(user_hash: &str, xsts_token: &str) -> Result<(String, u64)> {
    let (status, v) = http::post_json(MC_LOGIN, &json!({ "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}") }))?;
    if status != 200 {
        return Err(login_error_message(status, &v));
    }
    Ok((v["access_token"].as_str().ok_or("Minecraft's reply had no token")?.to_string(), v["expires_in"].as_u64().unwrap_or(86_400)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub uuid: String,
    pub name: String,
}

/// Dashed UUID form, which is what the game's arguments use.
pub fn dashed_uuid(id: &str) -> String {
    let id = id.replace('-', "");
    if id.len() != 32 {
        return id;
    }
    format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..])
}

/// Ownership: the account must have a Minecraft profile. Accounts bought on the Minecraft store
/// list their entitlements too; Game Pass accounts may list none but still have a profile.
pub fn parse_ownership(profile_status: u16, profile: &Value, entitlements: &Value) -> Result<Profile> {
    let owns_item = entitlements["items"].as_array().is_some_and(|items| {
        items.iter().any(|i| matches!(i["name"].as_str(), Some("product_minecraft") | Some("game_minecraft")))
    });
    match profile_status {
        200 => {
            let (id, name) = (profile["id"].as_str(), profile["name"].as_str());
            match (id, name) {
                (Some(id), Some(name)) => Ok(Profile { uuid: dashed_uuid(id), name: name.into() }),
                _ => Err("Minecraft's reply had no profile".into()),
            }
        }
        404 if owns_item => Err("This account owns Minecraft but has not created a profile. Open the official launcher once and choose a name.".into()),
        404 => Err("This Microsoft account does not own Minecraft: Java Edition.".into()),
        other => Err(format!("Could not read the Minecraft profile (status {other})")),
    }
}

pub fn check_ownership(mc_token: &str) -> Result<Profile> {
    let (_, entitlements) = http::get_json_bearer(MC_ENTITLEMENTS, mc_token)?;
    let (status, profile) = http::get_json_bearer(MC_PROFILE, mc_token)?;
    parse_ownership(status, &profile, &entitlements)
}

/// A signed-in session. The token is only ever held in memory.
#[derive(Clone)]
pub struct Session {
    pub access_token: String,
    pub expires_at: Instant,
    pub profile: Profile,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("profile", &self.profile).field("access_token", &"***").finish()
    }
}

impl Session {
    pub fn is_fresh(&self) -> bool {
        self.expires_at > Instant::now() + Duration::from_secs(120)
    }
}

/// From a Microsoft access token to a Minecraft session that owns the game.
pub fn session_from_microsoft(ms_access: &str) -> Result<Session> {
    let (xbl, _) = xbox_login(ms_access)?;
    let (xsts, hash) = xsts_authorize(&xbl)?;
    let (token, expires_in) = minecraft_login(&hash, &xsts)?;
    let profile = check_ownership(&token)?;
    Ok(Session { access_token: token, expires_at: Instant::now() + Duration::from_secs(expires_in), profile })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_code_replies() {
        let ok = parse_device_code(200, &json!({ "device_code": "dc", "user_code": "ABCD1234", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900, "interval": 5 })).unwrap();
        assert_eq!((ok.user_code.as_str(), ok.interval), ("ABCD1234", 5));
        let bad = parse_device_code(400, &json!({ "error": "unauthorized_client" })).unwrap_err();
        assert!(bad.contains("does not accept this application id"));
        assert!(parse_device_code(200, &json!({})).is_err());
        assert_eq!(device_code_start("  ").unwrap_err(), NO_CLIENT_ID);
    }

    #[test]
    fn token_replies_tell_waiting_from_failure() {
        assert_eq!(parse_token_reply(400, &json!({ "error": "authorization_pending" })), TokenPoll::Pending);
        assert_eq!(parse_token_reply(400, &json!({ "error": "slow_down" })), TokenPoll::SlowDown);
        assert!(matches!(parse_token_reply(400, &json!({ "error": "authorization_declined" })), TokenPoll::Failed(m) if m.contains("declined")));
        assert!(matches!(parse_token_reply(400, &json!({ "error": "expired_token" })), TokenPoll::Failed(m) if m.contains("expired")));
        assert!(matches!(parse_token_reply(400, &json!({ "error": "invalid_grant" })), TokenPoll::Failed(m) if m.contains("Sign in again")));
        assert_eq!(parse_token_reply(200, &json!({ "access_token": "a", "refresh_token": "r" })), TokenPoll::Done { access: "a".into(), refresh: "r".into() });
        assert!(matches!(parse_token_reply(200, &json!({ "access_token": "a" })), TokenPoll::Failed(_)));
    }

    #[test]
    fn xbox_errors_in_plain_words() {
        assert!(xsts_error_message(2148916233).contains("no Xbox profile"));
        assert!(xsts_error_message(2148916238).contains("child account"));
        assert!(xsts_error_message(2148916235).contains("country"));
        assert!(xsts_error_message(1).contains("error 1"));
        assert!(login_error_message(403, &json!({ "error": "INVALID_REGISTRATION" })).contains("approved by Mojang"));
        assert!(login_error_message(500, &json!({})).contains("500"));
    }

    #[test]
    fn ownership_needs_a_profile() {
        let owned = json!({ "items": [{ "name": "game_minecraft" }] });
        let none = json!({ "items": [] });
        let p = parse_ownership(200, &json!({ "id": "0123456789abcdef0123456789abcdef", "name": "Steve" }), &owned).unwrap();
        assert_eq!((p.name.as_str(), p.uuid.as_str()), ("Steve", "01234567-89ab-cdef-0123-456789abcdef"));
        // Game Pass: no entitlements listed, but a profile exists.
        assert!(parse_ownership(200, &json!({ "id": "0123456789abcdef0123456789abcdef", "name": "Alex" }), &none).is_ok());
        assert!(parse_ownership(404, &json!({}), &none).unwrap_err().contains("does not own"));
        assert!(parse_ownership(404, &json!({}), &owned).unwrap_err().contains("created a profile") || parse_ownership(404, &json!({}), &owned).unwrap_err().contains("has not created"));
        assert!(parse_ownership(500, &json!({}), &none).is_err());
        assert!(parse_ownership(200, &json!({}), &owned).is_err());
    }

    #[test]
    fn a_session_never_prints_its_token() {
        let s = Session { access_token: "secret-token-value".into(), expires_at: Instant::now() + Duration::from_secs(3600), profile: Profile { uuid: "u".into(), name: "n".into() } };
        assert!(!format!("{s:?}").contains("secret-token-value"));
        assert!(s.is_fresh());
    }
}
