//! Riot Client local HTTPS API, discovered via the lockfile
//! (`name:pid:port:password:protocol`). Self-signed cert, 127.0.0.1 only.

use crate::error::{AppError, AppResult};
use crate::vault::Ban;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lockfile {
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

impl Lockfile {
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.trim().split(':').collect();
        if parts.len() < 5 {
            return None;
        }
        Some(Self {
            pid: parts[1].parse().ok()?,
            port: parts[2].parse().ok()?,
            password: parts[3].to_string(),
            protocol: parts[4].to_string(),
        })
    }

    pub fn read() -> Option<Self> {
        let path = super::paths::lockfile()?;
        Self::parse(&std::fs::read_to_string(path).ok()?)
    }
}

/// State of the Riot Client login prompt (`GET /rso-authenticator/v1/authentication`).
/// Verified against a live client (Dec 2026): `type` is one of auth, multifactor, error,
/// success, …; `error` carries codes such as `auth_failure` or `rate_limited`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthPrompt {
    pub kind: String,
    pub error: String,
    /// Changes on every new response; used to ignore errors from earlier attempts.
    pub timestamp: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PromptState {
    /// Login form showing / still working.
    Pending,
    Multifactor,
    InvalidCredentials,
    RateLimited,
    Success,
    Other(String),
}

impl AuthPrompt {
    pub fn state(&self) -> PromptState {
        let err = self.error.to_lowercase();
        if err.contains("rate_limit") {
            return PromptState::RateLimited;
        }
        if err.contains("auth_failure") || err.contains("invalid_credentials") {
            return PromptState::InvalidCredentials;
        }
        match self.kind.as_str() {
            "multifactor" => PromptState::Multifactor,
            "success" => PromptState::Success,
            "auth" | "" if err.is_empty() => PromptState::Pending,
            _ if !err.is_empty() => PromptState::Other(err),
            other => PromptState::Other(other.to_string()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SignedInUser {
    /// Best-effort; Riot's userinfo shape varies between versions.
    pub username: Option<String>,
    pub riot_id: Option<String>,
    pub bans: Vec<Ban>,
    /// Riot platform id such as `euw1`.
    pub platform: Option<String>,
}

impl SignedInUser {
    /// The suspension that stops League/TFT, preferring the longest.
    pub fn league_ban(&self) -> Option<&Ban> {
        self.bans.iter().filter(|b| b.scope == "lol").max_by_key(|b| b.until_ms.unwrap_or(u64::MAX))
    }
}

/// Active suspensions in `ban.restrictions`. Chat restrictions are not bans.
fn parse_bans(info: &Value, now_ms: u64) -> Vec<Ban> {
    let Some(all) = info.pointer("/ban/restrictions").and_then(Value::as_array) else { return Vec::new() };
    all.iter()
        .filter_map(|r| {
            let scope = r["scope"].as_str()?.to_string();
            if scope.contains("chat") {
                return None;
            }
            let until_ms = match r["type"].as_str()? {
                "PERMANENT_BAN" => None,
                "TIME_BAN" => Some(r.pointer("/dat/expirationMillis")?.as_u64().filter(|e| *e > now_ms)?),
                _ => return None,
            };
            Some(Ban { scope, until_ms })
        })
        .collect()
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Clone)]
pub struct LocalApi {
    base: String,
    password: String,
    http: reqwest::Client,
}

impl LocalApi {
    pub fn new(lock: &Lockfile) -> AppResult<Self> {
        Self::with_base(format!("{}://127.0.0.1:{}", lock.protocol, lock.port), lock.password.clone())
    }

    pub fn with_base(base: String, password: String) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            // The client uses a self-signed cert; we only ever talk to 127.0.0.1.
            .danger_accept_invalid_certs(true)
            // A slow PC can leave the client busy for a while (especially while a game starts).
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| AppError::Unknown(e.to_string()))?;
        Ok(Self { base, password, http })
    }

    pub fn connect() -> Option<Self> {
        Lockfile::read().and_then(|l| Self::new(&l).ok())
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{}", self.base, path))
            .basic_auth("riot", Some(&self.password))
    }

    /// API is up and answering.
    pub async fn ping(&self) -> bool {
        self.req(reqwest::Method::GET, "/riotclient/region-locale")
            .send()
            .await
            .map(|r| r.status().as_u16() < 500)
            .unwrap_or(false)
    }

    /// `Some(user)` when an account is signed in, `None` when on the login screen.
    pub async fn signed_in_user(&self) -> AppResult<Option<SignedInUser>> {
        let resp = self
            .req(reqwest::Method::GET, "/rso-auth/v1/authorization/userinfo")
            .send()
            .await
            .map_err(|_| AppError::ClientNotResponding)?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        Ok(Some(parse_userinfo(&body)))
    }

    pub async fn sign_out(&self) -> AppResult<()> {
        self.req(reqwest::Method::DELETE, "/rso-auth/v1/session")
            .send()
            .await
            .map_err(|_| AppError::ClientNotResponding)?;
        Ok(())
    }

    /// `loginState` of the player session; `PendingLoginStrategy` means the
    /// login form is waiting. The response also holds tokens, which are ignored.
    pub async fn login_state(&self) -> Option<String> {
        let resp = self.req(reqwest::Method::GET, "/player-session-lifecycle/v1/session").send().await.ok()?;
        let body: Value = resp.json().await.ok()?;
        body.get("loginState")?.as_str().map(str::to_string)
    }

    pub async fn get_string(&self, path: &str) -> Option<String> {
        let resp = self.req(reqwest::Method::GET, path).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<String>().await.ok()
    }

    /// Asks the running client to start a game, without opening another client.
    /// Returns the HTTP status.
    pub async fn launch(&self, product_id: &str) -> AppResult<u16> {
        let path = format!("/product-launcher/v1/products/{product_id}/patchlines/live");
        self.req(reqwest::Method::POST, &path)
            .json(&serde_json::json!({}))
            .send()
            .await
            .map(|r| r.status().as_u16())
            .map_err(|_| AppError::ClientNotResponding)
    }

    pub async fn get_json(&self, path: &str) -> Option<Value> {
        let resp = self.req(reqwest::Method::GET, path).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json().await.ok()
    }

    pub async fn auth_prompt(&self) -> AppResult<AuthPrompt> {
        let resp = self
            .req(reqwest::Method::GET, "/rso-authenticator/v1/authentication")
            .send()
            .await
            .map_err(|_| AppError::ClientNotResponding)?;
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        Ok(parse_prompt(&body))
    }
}

pub fn parse_prompt(body: &Value) -> AuthPrompt {
    let s = |k: &str| body.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    AuthPrompt { kind: s("type"), error: s("error"), timestamp: s("timestamp") }
}

fn parse_userinfo(body: &Value) -> SignedInUser {
    // `userInfo` is usually a JSON string embedded in the response.
    let inner: Value = body
        .get("userInfo")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| body.clone());
    let s = |v: Option<&Value>| v.and_then(|x| x.as_str()).map(str::to_string);
    let username = s(inner.get("username"))
        .or_else(|| s(inner.pointer("/acct/username")))
        .or_else(|| s(inner.get("preferred_username")));
    let riot_id = match (s(inner.pointer("/acct/game_name")), s(inner.pointer("/acct/tag_line"))) {
        (Some(n), Some(t)) => Some(format!("{n}#{t}")),
        (Some(n), None) => Some(n),
        _ => None,
    };
    let platform = s(inner.pointer("/region/id"));
    SignedInUser { username, riot_id, bans: parse_bans(&inner, now_ms()), platform }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{basic_auth, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn parses_lockfile() {
        let l = Lockfile::parse("Riot Client:1234:51234:s3cr3t:https\n").unwrap();
        assert_eq!(l, Lockfile { pid: 1234, port: 51234, password: "s3cr3t".into(), protocol: "https".into() });
        assert!(Lockfile::parse("garbage").is_none());
        assert!(Lockfile::parse("a:b:c:d:e").is_none());
    }

    #[test]
    fn classifies_prompt_states() {
        use PromptState::*;
        let st = |v: Value| parse_prompt(&v).state();
        assert_eq!(st(json!({"type":"auth","error":""})), Pending);
        assert_eq!(st(json!({"type":"multifactor"})), Multifactor);
        assert_eq!(st(json!({"type":"auth","error":"auth_failure"})), InvalidCredentials);
        assert_eq!(st(json!({"type":"error","error":"rate_limited"})), RateLimited);
        assert_eq!(st(json!({"type":"success"})), Success);
        assert_eq!(st(json!({"type":"error","error":"boom"})), Other("boom".into()));
        assert_eq!(parse_prompt(&json!({"timestamp":"t1"})).timestamp, "t1");
    }

    #[test]
    fn reads_only_active_bans() {
        let info = |r: Value| json!({"ban": {"restrictions": r}});
        let timed = |scope: &str, end: u64| json!({"scope":scope,"type":"TIME_BAN","dat":{"expirationMillis":end}});
        assert!(parse_bans(&info(json!([])), 100).is_empty());
        assert!(parse_bans(&info(json!([timed("lol", 50), timed("riot-chat", 500)])), 100).is_empty());
        let bans = parse_bans(&info(json!([timed("lol", 500), {"scope":"lol","type":"PERMANENT_BAN"}])), 100);
        let user = SignedInUser { username: None, riot_id: None, bans, platform: None };
        assert_eq!(user.league_ban().unwrap().until_ms, None, "permanent wins");
    }

    #[test]
    fn parses_userinfo_shapes() {
        let embedded = json!({"userInfo": "{\"username\":\"valomain\",\"acct\":{\"game_name\":\"Ace\",\"tag_line\":\"EUW\"}}"});
        let u = parse_userinfo(&embedded);
        assert_eq!(u.username.as_deref(), Some("valomain"));
        assert_eq!(u.riot_id.as_deref(), Some("Ace#EUW"));
        let u = parse_userinfo(&json!({"preferred_username":"x"}));
        assert_eq!(u.username.as_deref(), Some("x"));
    }

    #[tokio::test]
    async fn talks_to_mock_client() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/rso-auth/v1/authorization/userinfo"))
            .and(basic_auth("riot", "pw"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"userInfo":"{\"username\":\"lolacc\"}"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/rso-authenticator/v1/authentication"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"type":"multifactor","timestamp":"x"})))
            .mount(&server)
            .await;

        let api = LocalApi::with_base(server.uri(), "pw".into()).unwrap();
        let user = api.signed_in_user().await.unwrap().unwrap();
        assert_eq!(user.username.as_deref(), Some("lolacc"));
        assert_eq!(api.auth_prompt().await.unwrap().state(), PromptState::Multifactor);

        let wrong_pw = LocalApi::with_base(server.uri(), "nope".into()).unwrap();
        assert!(wrong_pw.signed_in_user().await.unwrap().is_none());
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Read-only check against a running Riot Client: `cargo test live -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_client_readonly() {
        let api = LocalApi::connect().expect("lockfile not found: is the Riot Client running?");
        assert!(api.ping().await, "local API not answering");
        let user = api.signed_in_user().await.unwrap();
        println!("signed in: {}", user.is_some());
        if let Some(u) = user {
            println!("username parsed: {}, riot id parsed: {}", u.username.is_some(), u.riot_id.is_some());
        }
        let p = api.auth_prompt().await.unwrap();
        println!("login state={:?}", api.login_state().await);
        println!("prompt type={:?} state={:?}", p.kind, p.state());
    }
}
