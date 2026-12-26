//! Signing in with Google, GitHub or an OpenID Connect provider (issue #19).
//!
//! 1. `GET /api/oauth/{provider}/start` sends the browser to the provider. A
//!    random secret goes into a short-lived cookie; `state`, the PKCE verifier
//!    and `nonce` are derived from it, so the server keeps nothing in between.
//! 2. `GET /api/oauth/{provider}/callback` is where the provider sends it back.
//!    The `state` must come from this browser's cookie. The server trades the
//!    code for who the person is, finds their account and starts a session like
//!    any other.
//!
//! **No account is ever created here**, also when sign-up is open. The person
//! must have one: linked to this provider before, or with an email that the
//! provider has confirmed. The rules are in [`rahvo_domain::oauth`].
//!
//! Both routes are pages the browser opens, not calls of the app. So what goes
//! wrong is a redirect to `/sign-in?error=<code>&provider=<id>`, where the app
//! explains it in the person's language.

use std::{
    collections::HashMap,
    fmt,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use rahvo_domain::oauth::{Account, ProviderEmail, Refusal, confirmed_emails, link};
use rand_core::{OsRng, RngCore};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::sync::OnceCell;
use uuid::Uuid;

use super::session;
use crate::{
    ApiError, AppState,
    https::{Client, encode_form},
};

/// The cookie that ties the way back to the browser that left.
const COOKIE: &str = "rahvo_oauth";
const COOKIE_PATH: &str = "/api/oauth";
/// How long someone may take at the provider.
const MINUTES: i64 = 10;
/// How far the provider's clock may be off.
const CLOCK_SKEW: i64 = 60;

/// A client secret, kept out of `{:?}`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// A provider this server offers (see `config.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    /// In the routes: `google`, `github` or `oidc`.
    pub id: &'static str,
    /// What people call it.
    pub name: String,
    pub client_id: String,
    pub client_secret: Secret,
    pub kind: Kind,
}

/// How to ask the provider who somebody is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// OpenID Connect: everything else is in the issuer's discovery document.
    Oidc { issuer: String },
    /// GitHub has OAuth, but no OpenID Connect for people.
    GitHub { site: String, api: String },
}

impl Kind {
    pub fn google() -> Self {
        Self::Oidc {
            issuer: "https://accounts.google.com".to_owned(),
        }
    }

    pub fn github() -> Self {
        Self::GitHub {
            site: "https://github.com".to_owned(),
            api: "https://api.github.com".to_owned(),
        }
    }
}

/// The providers of this server; none unless configured.
#[derive(Clone, Default)]
pub struct Providers {
    list: Arc<[Provider]>,
    /// `RAHVO_PUBLIC_URL`, without a trailing slash.
    public_url: Option<String>,
}

struct Provider {
    config: ProviderConfig,
    client: Client,
    /// Read on first use, so a provider that is down doesn't stop the server.
    discovery: OnceCell<Discovery>,
}

/// What Rahvo uses of `/.well-known/openid-configuration`.
#[derive(Debug, Clone)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: Option<String>,
    /// The client secret goes into the form, not into `Authorization`.
    secret_in_form: bool,
}

/// Somebody, as the provider knows them.
#[derive(Debug, PartialEq, Eq)]
struct Person {
    subject: String,
    emails: Vec<ProviderEmail>,
}

/// Why somebody is back at the sign-in screen.
#[derive(Debug)]
enum Failure {
    Refused(Refusal),
    /// They said no at the provider.
    Cancelled,
    /// Not this browser's, or too late.
    Expired,
    /// The provider, or how it is set up here. The text is for the log.
    Provider(String),
    /// Already logged.
    Server,
}

impl Failure {
    fn code(&self) -> &'static str {
        match self {
            Self::Refused(refusal) => refusal.code(),
            Self::Cancelled => "oauth_cancelled",
            Self::Expired => "oauth_expired",
            Self::Provider(_) => "oauth_failed",
            Self::Server => "internal",
        }
    }
}

impl From<String> for Failure {
    fn from(error: String) -> Self {
        Self::Provider(error)
    }
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        // Logs it.
        let _ = ApiError::from(error);
        Self::Server
    }
}

impl Providers {
    pub fn new(configs: Vec<ProviderConfig>, public_url: Option<String>) -> Self {
        if configs.is_empty() {
            return Self::default();
        }
        let client = Client::default();
        Self {
            list: configs
                .into_iter()
                .map(|config| Provider {
                    config,
                    client: client.clone(),
                    discovery: OnceCell::new(),
                })
                .collect(),
            public_url: public_url.map(|url| url.trim_end_matches('/').to_owned()),
        }
    }

    /// For the sign-in screen.
    pub fn offered(&self) -> Vec<api_types::SignInProvider> {
        self.list
            .iter()
            .map(|provider| api_types::SignInProvider {
                id: provider.config.id.to_owned(),
                name: provider.config.name.clone(),
            })
            .collect()
    }

    fn find(&self, id: &str) -> Result<&Provider, ApiError> {
        self.list
            .iter()
            .find(|provider| provider.config.id == id)
            .ok_or_else(|| ApiError::not_found("This server has no such sign-in provider"))
    }

    /// The address the provider sends people back to. It must be registered
    /// there, so a made-up `Host` leads nowhere.
    fn redirect_uri(&self, provider: &Provider, headers: &HeaderMap) -> Result<String, Failure> {
        let base = match &self.public_url {
            Some(url) => url.clone(),
            None => {
                let host = headers
                    .get(header::HOST)
                    .and_then(|host| host.to_str().ok())
                    .ok_or_else(|| "a request without a Host: set RAHVO_PUBLIC_URL".to_owned())?;
                let scheme = if session::is_https(headers) {
                    "https"
                } else {
                    "http"
                };
                format!("{scheme}://{host}")
            }
        };
        Ok(format!("{base}/api/oauth/{}/callback", provider.config.id))
    }
}

/// One try at signing in: everything comes from the secret in the cookie.
struct Attempt<'a> {
    provider: &'static str,
    secret: &'a str,
}

impl Attempt<'_> {
    fn derive(&self, what: &str) -> String {
        let text = format!("{what}:{}:{}", self.provider, self.secret);
        URL_SAFE_NO_PAD.encode(Sha256::digest(text.as_bytes()))
    }

    fn state(&self) -> String {
        self.derive("state")
    }

    fn nonce(&self) -> String {
        self.derive("nonce")
    }

    fn verifier(&self) -> String {
        self.derive("verifier")
    }

    /// PKCE's S256.
    fn challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier().as_bytes()))
    }
}

impl Provider {
    async fn discovery(&self, issuer: &str) -> Result<&Discovery, Failure> {
        self.discovery
            .get_or_try_init(|| async {
                let url = format!(
                    "{}/.well-known/openid-configuration",
                    issuer.trim_end_matches('/')
                );
                let document = self.client.get(&url, None).await?;
                Discovery::read(&document, issuer)
            })
            .await
            .map_err(Failure::Provider)
    }

    /// Where the browser goes to sign in.
    async fn authorize_url(
        &self,
        attempt: &Attempt<'_>,
        redirect_uri: &str,
    ) -> Result<String, Failure> {
        let (state, challenge, nonce) = (attempt.state(), attempt.challenge(), attempt.nonce());
        let mut query = vec![
            ("response_type", "code"),
            ("client_id", self.config.client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("state", state.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ];
        let endpoint = match &self.config.kind {
            Kind::Oidc { issuer } => {
                query.push(("scope", "openid email"));
                query.push(("nonce", nonce.as_str()));
                self.discovery(issuer).await?.authorization_endpoint.clone()
            }
            Kind::GitHub { site, .. } => {
                query.push(("scope", "user:email"));
                format!("{site}/login/oauth/authorize")
            }
        };
        let separator = if endpoint.contains('?') { '&' } else { '?' };
        Ok(format!("{endpoint}{separator}{}", encode_form(&query)))
    }

    /// Trades the code for who the person is.
    async fn person(
        &self,
        attempt: &Attempt<'_>,
        code: &str,
        redirect_uri: &str,
    ) -> Result<Person, Failure> {
        match &self.config.kind {
            Kind::Oidc { issuer } => {
                let discovery = self.discovery(issuer).await?;
                self.oidc_person(discovery, attempt, code, redirect_uri)
                    .await
            }
            Kind::GitHub { site, api } => {
                let url = format!("{site}/login/oauth/access_token");
                let answer = self.trade(&url, true, attempt, code, redirect_uri).await?;
                self.github_person(api, &answer).await
            }
        }
    }

    /// The token endpoint's answer to the code.
    async fn trade(
        &self,
        url: &str,
        secret_in_form: bool,
        attempt: &Attempt<'_>,
        code: &str,
        redirect_uri: &str,
    ) -> Result<Value, Failure> {
        let verifier = attempt.verifier();
        let (id, secret) = (&self.config.client_id, &self.config.client_secret.0);
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier.as_str()),
        ];
        let authorization = if secret_in_form {
            form.push(("client_id", id.as_str()));
            form.push(("client_secret", secret.as_str()));
            None
        } else {
            Some(basic(id, secret))
        };
        let answer = self
            .client
            .post_form(url, authorization.as_deref(), &form)
            .await?;
        // GitHub answers its errors with 200.
        match answer["error"].as_str() {
            Some(error) => Err(Failure::Provider(format!("{url} answered {error}"))),
            None => Ok(answer),
        }
    }

    async fn oidc_person(
        &self,
        discovery: &Discovery,
        attempt: &Attempt<'_>,
        code: &str,
        redirect_uri: &str,
    ) -> Result<Person, Failure> {
        let answer = self
            .trade(
                &discovery.token_endpoint,
                discovery.secret_in_form,
                attempt,
                code,
                redirect_uri,
            )
            .await?;
        let token = text(&answer, "id_token")?;
        let claims = claims_in(token)?;
        let subject = check_claims(
            &claims,
            &discovery.issuer,
            &self.config.client_id,
            &attempt.nonce(),
            now(),
        )?;
        // Some providers only tell the email at the userinfo endpoint.
        let emails = match &discovery.userinfo_endpoint {
            Some(url) if claims["email"].is_null() => {
                let access = format!("Bearer {}", text(&answer, "access_token")?);
                let info = self.client.get(url, Some(&access)).await?;
                if info["sub"].as_str() != Some(subject.as_str()) {
                    return Err(Failure::Provider(format!("{url} is about someone else")));
                }
                emails_in(&info)
            }
            _ => emails_in(&claims),
        };
        Ok(Person { subject, emails })
    }

    async fn github_person(&self, api: &str, answer: &Value) -> Result<Person, Failure> {
        let access = format!("Bearer {}", text(answer, "access_token")?);
        let user = self
            .client
            .get(&format!("{api}/user"), Some(&access))
            .await?;
        // The number, not the login: people change their login, and the old one
        // becomes free for somebody else.
        let subject = user["id"]
            .as_u64()
            .ok_or_else(|| format!("{api}/user has no id"))?
            .to_string();
        let emails = self
            .client
            .get(&format!("{api}/user/emails?per_page=100"), Some(&access))
            .await?;
        let emails = emails
            .as_array()
            .ok_or_else(|| format!("{api}/user/emails is not a list"))?
            .iter()
            .filter_map(|entry| {
                Some(ProviderEmail {
                    email: entry["email"].as_str()?.to_owned(),
                    verified: entry["verified"] == true,
                    primary: entry["primary"] == true,
                })
            })
            .collect();
        Ok(Person { subject, emails })
    }

    /// The provider in `identities`. Another issuer is another provider: its
    /// ids name other people.
    fn key(&self) -> String {
        match &self.config.kind {
            Kind::Oidc { issuer } if self.config.id == "oidc" => {
                format!("oidc:{}", issuer.trim_end_matches('/'))
            }
            _ => self.config.id.to_owned(),
        }
    }
}

impl Discovery {
    fn read(document: &Value, issuer: &str) -> Result<Self, String> {
        let found = text(document, "issuer")?;
        if found.trim_end_matches('/') != issuer.trim_end_matches('/') {
            return Err(format!("{issuer} says that it is {found}"));
        }
        let methods = document["token_endpoint_auth_methods_supported"].as_array();
        Ok(Self {
            issuer: found.to_owned(),
            authorization_endpoint: text(document, "authorization_endpoint")?.to_owned(),
            token_endpoint: text(document, "token_endpoint")?.to_owned(),
            userinfo_endpoint: document["userinfo_endpoint"].as_str().map(str::to_owned),
            // Without a list, the standard's default is `client_secret_basic`.
            secret_in_form: methods
                .is_some_and(|methods| methods.iter().any(|method| method == "client_secret_post")),
        })
    }
}

/// A field of a provider's answer that must be there. The error names the field
/// only: the answer holds tokens.
fn text<'a>(answer: &'a Value, field: &str) -> Result<&'a str, String> {
    answer[field]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("the provider's answer has no {field}"))
}

/// `client_secret_basic` (RFC 6749, 2.3.1): both parts are form-encoded first.
fn basic(id: &str, secret: &str) -> String {
    let encode =
        |value: &str| form_urlencoded::byte_serialize(value.as_bytes()).collect::<String>();
    let pair = format!("{}:{}", encode(id), encode(secret));
    format!("Basic {}", STANDARD.encode(pair))
}

/// What an id token says. Its signature is not checked: it came straight from
/// the provider's token endpoint over TLS, which says the same (OpenID Connect
/// Core 3.1.3.7, point 6). A token from anywhere else must not come here.
fn claims_in(token: &str) -> Result<Value, String> {
    token
        .split('.')
        .nth(1)
        .and_then(|part| URL_SAFE_NO_PAD.decode(part.trim_end_matches('=')).ok())
        .and_then(|json| serde_json::from_slice(&json).ok())
        .ok_or_else(|| "the id token cannot be read".to_owned())
}

/// Checks that an id token is from this provider, for this server, for this
/// try and still valid; returns the person's id.
fn check_claims(
    claims: &Value,
    issuer: &str,
    client_id: &str,
    nonce: &str,
    now: i64,
) -> Result<String, String> {
    // Google may leave `https://` out.
    let bare = |issuer: &str| issuer.trim_start_matches("https://").to_owned();
    if bare(text(claims, "iss")?) != bare(issuer) {
        return Err("the id token is from another issuer".to_owned());
    }
    let for_us = match &claims["aud"] {
        Value::Array(list) => list.iter().any(|aud| aud == client_id),
        aud => aud == client_id,
    };
    let azp = &claims["azp"];
    if !for_us || !(azp.is_null() || azp == client_id) {
        return Err("the id token is for another client".to_owned());
    }
    if claims["nonce"] != nonce {
        return Err("the id token is from another try".to_owned());
    }
    // A whole number of seconds, but the standard allows a fraction.
    let expires = claims["exp"].as_f64().unwrap_or_default() as i64;
    if expires.saturating_add(CLOCK_SKEW) <= now {
        return Err("the id token has expired".to_owned());
    }
    Ok(text(claims, "sub")?.to_owned())
}

fn emails_in(claims: &Value) -> Vec<ProviderEmail> {
    claims["email"]
        .as_str()
        .map(|email| ProviderEmail {
            email: email.to_owned(),
            verified: claims["email_verified"] == true,
            primary: true,
        })
        .into_iter()
        .collect()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

/// The account this person may open, linking it the first time.
/// The provider confirming the account's own email confirms it for Rahvo too.
async fn account_for(pool: &PgPool, provider: &str, person: &Person) -> Result<Uuid, Failure> {
    let id = find_or_link(pool, provider, person).await?;
    let emails = confirmed_emails(&person.emails);
    sqlx::query(
        "UPDATE users SET email_confirmed_at = now()
         WHERE id = $1 AND email = ANY($2) AND email_confirmed_at IS NULL",
    )
    .bind(id)
    .bind(&emails)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn find_or_link(pool: &PgPool, provider: &str, person: &Person) -> Result<Uuid, Failure> {
    if let Some(id) = linked_user(pool, provider, &person.subject).await? {
        return Ok(id);
    }
    let emails = confirmed_emails(&person.emails);
    if emails.is_empty() {
        return Err(Refusal::EmailUnconfirmed.into());
    }
    let found: Option<(Uuid, bool, bool, bool)> = sqlx::query_as(
        "SELECT u.id, u.email_trusted, u.email_confirmed_at IS NOT NULL,
                EXISTS (SELECT 1 FROM identities i WHERE i.user_id = u.id AND i.provider = $2)
         FROM users u
         WHERE u.email = ANY($1)
         ORDER BY array_position($1, u.email)
         LIMIT 1",
    )
    .bind(&emails)
    .bind(provider)
    .fetch_optional(pool)
    .await?;
    let id = link(
        found.map(|(id, email_trusted, email_confirmed, linked)| Account {
            id,
            email_trusted,
            email_confirmed,
            linked,
        }),
    )?;
    let added = sqlx::query(
        "INSERT INTO identities (user_id, provider, subject) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(provider)
    .bind(&person.subject)
    .execute(pool)
    .await?
    .rows_affected();
    if added == 1 {
        tracing::info!(user = %id, provider, "an account was linked to a sign-in provider");
        return Ok(id);
    }
    // Another request linked one of the two in the meantime.
    linked_user(pool, provider, &person.subject)
        .await?
        .ok_or_else(|| Refusal::OtherLinked.into())
}

async fn linked_user(
    pool: &PgPool,
    provider: &str,
    subject: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT user_id FROM identities WHERE provider = $1 AND subject = $2")
        .bind(provider)
        .bind(subject)
        .fetch_optional(pool)
        .await
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/oauth/{provider}/start", get(start))
        .route("/api/oauth/{provider}/callback", get(callback))
}

async fn start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let provider = state.providers.find(&id)?;
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let secret = URL_SAFE_NO_PAD.encode(bytes);
    let attempt = Attempt {
        provider: provider.config.id,
        secret: &secret,
    };
    let url = match state.providers.redirect_uri(provider, &headers) {
        Ok(redirect_uri) => provider.authorize_url(&attempt, &redirect_uri).await,
        Err(failure) => Err(failure),
    };
    Ok(match url {
        Ok(url) => {
            let cookie = format!("{COOKIE}={secret}; Max-Age={}", MINUTES * 60);
            redirect(&url, [session::cookie(&cookie, COOKIE_PATH, &headers)])
        }
        Err(failure) => back_to_sign_in(provider, &failure, &headers),
    })
}

async fn callback(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let provider = state.providers.find(&id)?;
    Ok(match finish(&state, provider, &query, &headers).await {
        Ok(token) => redirect(
            "/",
            [
                session::set_cookie(&token, &headers),
                clear_cookie(&headers),
            ],
        ),
        Err(failure) => back_to_sign_in(provider, &failure, &headers),
    })
}

/// The way back, up to the new session's token.
async fn finish(
    state: &AppState,
    provider: &Provider,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
) -> Result<String, Failure> {
    let secret = session::cookie_in(headers, COOKIE).ok_or(Failure::Expired)?;
    let attempt = Attempt {
        provider: provider.config.id,
        secret,
    };
    if query.get("state") != Some(&attempt.state()) {
        return Err(Failure::Expired);
    }
    match query.get("error").map(String::as_str) {
        None => {}
        Some("access_denied") => return Err(Failure::Cancelled),
        Some(error) => return Err(Failure::Provider(format!("it answered {error:?}"))),
    }
    let code = query
        .get("code")
        .ok_or_else(|| "it sent no code".to_owned())?;
    let redirect_uri = state.providers.redirect_uri(provider, headers)?;
    let person = provider.person(&attempt, code, &redirect_uri).await?;
    let user_id = account_for(&state.pool, &provider.key(), &person).await?;
    session::start(&state.pool, user_id, Some(&provider.config.name))
        .await
        .map_err(|_| Failure::Server)
}

fn clear_cookie(headers: &HeaderMap) -> HeaderValue {
    session::cookie(&format!("{COOKIE}=; Max-Age=0"), COOKIE_PATH, headers)
}

fn back_to_sign_in(provider: &Provider, failure: &Failure, headers: &HeaderMap) -> Response {
    let id = provider.config.id;
    match failure {
        Failure::Provider(error) => tracing::warn!(provider = id, "signing in failed: {error}"),
        _ => tracing::info!(provider = id, "signing in refused: {}", failure.code()),
    }
    let query = encode_form(&[("error", failure.code()), ("provider", id)]);
    redirect(&format!("/sign-in?{query}"), [clear_cookie(headers)])
}

/// 303 with these cookies, never kept by a cache.
fn redirect(url: &str, cookies: impl IntoIterator<Item = HeaderValue>) -> Response {
    let Ok(location) = HeaderValue::from_str(url) else {
        tracing::error!("a provider's address is not a valid URL");
        return ApiError::internal().into_response();
    };
    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, location);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    for cookie in cookies {
        headers.append(header::SET_COOKIE, cookie);
    }
    (StatusCode::SEE_OTHER, headers).into_response()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ISSUER: &str = "https://id.example.com";

    fn claims() -> Value {
        json!({
            "iss": ISSUER,
            "aud": "rahvo",
            "sub": "person-1",
            "nonce": "n0nce",
            "exp": 2_000,
        })
    }

    fn check(claims: &Value) -> Result<String, String> {
        check_claims(claims, ISSUER, "rahvo", "n0nce", 1_000)
    }

    #[test]
    fn an_id_token_must_be_ours_fresh_and_of_this_try() {
        assert_eq!(check(&claims()).unwrap(), "person-1");
        for (field, value) in [
            ("iss", json!("https://evil.example.com")),
            ("iss", json!(null)),
            ("aud", json!("another-app")),
            ("aud", json!(["another-app"])),
            ("aud", json!(null)),
            ("azp", json!("another-app")),
            ("nonce", json!("another")),
            ("nonce", json!(null)),
            ("exp", json!(900)),
            ("exp", json!(null)),
            ("sub", json!("")),
            ("sub", json!(null)),
        ] {
            let mut claims = claims();
            claims[field] = value.clone();
            assert!(check(&claims).is_err(), "{field}: {value}");
        }
    }

    #[test]
    fn an_id_token_may_have_a_list_of_audiences_and_a_bare_issuer() {
        let mut claims = claims();
        claims["aud"] = json!(["rahvo", "another-app"]);
        claims["azp"] = json!("rahvo");
        claims["iss"] = json!("id.example.com");
        // Just expired, within what the clocks may differ.
        claims["exp"] = json!(990);
        assert!(check(&claims).is_ok());
    }

    #[test]
    fn claims_come_from_the_middle_of_the_token() {
        let token = format!("e30.{}.", URL_SAFE_NO_PAD.encode(claims().to_string()));
        assert_eq!(claims_in(&token).unwrap(), claims());
        for token in ["", "a.b.c", "e30", "e30.!!.x"] {
            assert!(claims_in(token).is_err(), "{token}");
        }
    }

    #[test]
    fn an_email_is_confirmed_only_when_the_provider_says_so() {
        let verified = |value: Value| {
            emails_in(&json!({ "email": "ana@example.com", "email_verified": value }))[0].verified
        };
        assert!(verified(json!(true)));
        for value in [json!(false), json!(null), json!("true"), json!(1)] {
            assert!(!verified(value.clone()), "{value}");
        }
        assert!(emails_in(&json!({})).is_empty());
    }

    #[test]
    fn the_discovery_document_must_be_the_issuers_own() {
        let mut document = json!({
            "issuer": "https://id.example.com/",
            "authorization_endpoint": "https://id.example.com/authorize",
            "token_endpoint": "https://id.example.com/token",
        });
        let read = Discovery::read(&document, ISSUER).unwrap();
        assert_eq!(read.issuer, "https://id.example.com/");
        assert!(!read.secret_in_form);
        document["token_endpoint_auth_methods_supported"] = json!(["client_secret_post"]);
        assert!(Discovery::read(&document, ISSUER).unwrap().secret_in_form);
        assert!(Discovery::read(&document, "https://other.example.com").is_err());
        document["token_endpoint"] = json!(null);
        assert!(Discovery::read(&document, ISSUER).is_err());
    }

    #[test]
    fn the_secret_is_escaped_in_the_authorization_header() {
        let header = basic("rahvo", "a:b c");
        let decoded = STANDARD
            .decode(header.strip_prefix("Basic ").unwrap())
            .unwrap();
        assert_eq!(decoded, b"rahvo:a%3Ab+c");
    }

    #[test]
    fn an_attempt_gives_three_unrelated_values_that_differ_per_provider() {
        let attempt = |provider| Attempt {
            provider,
            secret: "s3cret",
        };
        let google = attempt("google");
        assert_eq!(google.state(), attempt("google").state());
        assert_ne!(google.state(), attempt("github").state());
        assert_ne!(google.state(), google.nonce());
        assert_ne!(google.state(), google.verifier());
        // RFC 7636: 43 to 128 characters.
        assert_eq!(google.verifier().len(), 43);
        assert_ne!(google.challenge(), google.verifier());
    }

    #[test]
    fn a_secret_stays_out_of_the_log() {
        let secret = format!("{:?}", Secret("hunter2".to_owned()));
        assert!(!secret.contains("hunter2"), "{secret}");
    }
}
