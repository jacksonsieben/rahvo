//! The Enable Banking client against a pretend API that answers the JSON in
//! `fixtures/enable_banking/`. No database, no network.

use std::sync::{Arc, Mutex};

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
    signature::{KeyPair as _, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey},
};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    extract::Request,
    http::StatusCode,
    response::IntoResponse,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use chrono::{DateTime, NaiveDate, Utc};
use rahvo_api::enable_banking::*;
use serde_json::{Value, json};

const APP_ID: &str = "11111111-2222-4333-8444-555555555555";
const SESSION: &str = "33333333-3333-4333-8333-333333333333";
const ACCOUNT: &str = "44444444-4444-4444-8444-444444444444";

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/enable_banking/", $name, ".json"))
    };
}

/// A request the pretend API got.
struct Seen {
    /// `GET /sessions/1?a=b`
    line: String,
    authorization: String,
    body: Bytes,
}

/// A pretend API that answers `answers` in turn, and the client for it.
struct Pretend {
    client: EnableBanking,
    key: KeyPair,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Pretend {
    async fn answering(answers: &[(u16, &'static str)]) -> Self {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let answers = Arc::new(Mutex::new(answers.to_vec()));
        let handler = {
            let seen = seen.clone();
            move |request: Request| async move {
                let (parts, body) = request.into_parts();
                let body = to_bytes(body, usize::MAX).await.unwrap();
                seen.lock().unwrap().push(Seen {
                    line: format!("{} {}", parts.method, parts.uri),
                    authorization: parts.headers["authorization"].to_str().unwrap().to_owned(),
                    body,
                });
                let (status, body) = answers.lock().unwrap().remove(0);
                (StatusCode::from_u16(status).unwrap(), body).into_response()
            }
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().fallback(handler);
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
        let application = Application::new(APP_ID, &pem(&key)).unwrap();
        Self {
            client: EnableBanking::at(address, application),
            key,
            seen,
        }
    }

    fn lines(&self) -> Vec<String> {
        let seen = self.seen.lock().unwrap();
        seen.iter().map(|request| request.line.clone()).collect()
    }
}

fn pem(key: &KeyPair) -> String {
    let der: Pkcs8V1Der<'_> = key.as_der().unwrap();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    )
}

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn moment(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

#[tokio::test]
async fn every_call_is_signed_by_the_application() {
    let pretend = Pretend::answering(&[(200, fixture!("application"))]).await;
    let found = pretend.client.application().await.unwrap();
    assert_eq!(found.name, "Rahvo at home");
    assert_eq!(found.environment, Environment::Production);
    assert!(found.active);
    assert_eq!(pretend.lines(), ["GET /application"]);

    let seen = pretend.seen.lock().unwrap();
    let token = seen[0].authorization.strip_prefix("Bearer ").unwrap();
    let (signed, signature) = token.rsplit_once('.').unwrap();
    UnparsedPublicKey::new(
        &RSA_PKCS1_2048_8192_SHA256,
        pretend.key.public_key().as_ref(),
    )
    .verify(
        signed.as_bytes(),
        &URL_SAFE_NO_PAD.decode(signature).unwrap(),
    )
    .expect("signed with the application's key");

    let part = |text: &str| -> Value {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).unwrap()).unwrap()
    };
    let (header, claims) = signed.split_once('.').unwrap();
    assert_eq!(
        part(header),
        json!({ "typ": "JWT", "alg": "RS256", "kid": APP_ID })
    );
    let claims = part(claims);
    assert_eq!(claims["iss"], "enablebanking.com");
    assert_eq!(claims["aud"], "api.enablebanking.com");
    let (issued, expires) = (
        claims["iat"].as_i64().unwrap(),
        claims["exp"].as_i64().unwrap(),
    );
    let now = Utc::now().timestamp();
    assert!(issued <= now && now < expires, "{issued} {now} {expires}");
    assert!(expires - issued <= 86_400, "at most a day");
}

#[tokio::test]
async fn banks_of_a_country() {
    let pretend = Pretend::answering(&[(200, fixture!("aspsps"))]).await;
    let banks = pretend.client.banks("FI").await.unwrap();
    assert_eq!(
        pretend.lines(),
        ["GET /aspsps?country=FI&psu_type=personal&service=AIS"]
    );
    assert_eq!(banks.len(), 2);
    assert_eq!(banks[0].name, "Example Bank");
    assert_eq!(banks[0].maximum_consent_validity, 180 * 86_400);
    assert!(!banks[0].beta && banks[1].beta);
}

#[tokio::test]
async fn a_consent_becomes_a_session() {
    let pretend = Pretend::answering(&[
        (200, fixture!("auth")),
        (200, fixture!("session-created")),
        (200, fixture!("session")),
        (200, r#"{"message":"OK"}"#),
    ])
    .await;
    let client = &pretend.client;

    let started = client
        .authorize(&AuthorizationRequest {
            access: Access {
                valid_until: moment("2027-06-15T10:00:00Z"),
            },
            bank: BankRef {
                name: "Example Bank".to_owned(),
                country: "FI".to_owned(),
            },
            state: "a-state".to_owned(),
            redirect_url: "https://rahvo.example.com/api/connections/callback".to_owned(),
            psu_type: PsuType::Personal,
            language: None,
        })
        .await
        .unwrap();
    assert!(started.url.starts_with("https://tilisy.example.com/"));

    let created = client.create_session("a-code").await.ok().unwrap();
    assert_eq!(created.session_id.secret(), SESSION);
    assert_eq!(created.bank.name, "Example Bank");
    assert_eq!(created.access.valid_until, moment("2027-06-15T10:00:00Z"));
    let [first, second] = created.accounts.as_slice() else {
        panic!("two accounts");
    };
    assert_eq!(first.uid.as_ref().unwrap().secret(), ACCOUNT);
    assert_eq!(first.kind, AccountKind::Current);
    let iban = first.account_id.as_ref().unwrap().iban.as_deref();
    assert_eq!(iban, Some("FI2112345600000785"));
    assert!(second.uid.is_none(), "listed, but can't be read");
    assert_eq!(second.kind, AccountKind::Other, "a type added later");

    let session = client.session(&created.session_id).await.unwrap();
    assert_eq!(session.status, SessionStatus::Authorized);
    assert_eq!(session.accounts, [AccountUid::new(ACCOUNT)]);
    assert_eq!(session.access.valid_until, moment("2027-06-15T10:00:00Z"));
    client.delete_session(&created.session_id).await.unwrap();

    assert_eq!(
        pretend.lines(),
        [
            "POST /auth".to_owned(),
            "POST /sessions".to_owned(),
            format!("GET /sessions/{SESSION}"),
            format!("DELETE /sessions/{SESSION}"),
        ]
    );
    let seen = pretend.seen.lock().unwrap();
    let body = |at: usize| serde_json::from_slice::<Value>(&seen[at].body).unwrap();
    assert_eq!(
        body(0),
        json!({
            "access": { "valid_until": "2027-06-15T10:00:00Z" },
            "aspsp": { "name": "Example Bank", "country": "FI" },
            "state": "a-state",
            "redirect_url": "https://rahvo.example.com/api/connections/callback",
            "psu_type": "personal",
        })
    );
    assert_eq!(body(1), json!({ "code": "a-code" }));
}

#[tokio::test]
async fn an_account_and_its_balances() {
    let pretend =
        Pretend::answering(&[(200, fixture!("details")), (200, fixture!("balances"))]).await;
    let uid = AccountUid::new(ACCOUNT);
    let account = pretend.client.account(&uid).await.ok().unwrap();
    assert_eq!(account.kind, AccountKind::Savings);
    assert_eq!(account.currency, "EUR");

    let balances = pretend.client.balances(&uid).await.ok().unwrap();
    assert_eq!(balances.len(), 2);
    assert_eq!(balances[0].kind, "CLBD");
    assert_eq!(balances[0].amount.amount, "1234.56");
    assert_eq!(balances[0].reference_date, Some(day("2026-12-16")));
    assert_eq!(balances[1].amount.amount, "-20.00");
    assert_eq!(
        pretend.lines(),
        [
            format!("GET /accounts/{ACCOUNT}/details"),
            format!("GET /accounts/{ACCOUNT}/balances"),
        ]
    );
}

#[tokio::test]
async fn transactions_come_in_pages_with_everything_the_bank_sent() {
    let pretend = Pretend::answering(&[
        (200, fixture!("transactions-1")),
        (200, fixture!("transactions-2")),
    ])
    .await;
    let uid = AccountUid::new(ACCOUNT);
    let query = TransactionQuery {
        date_from: Some(day("2026-12-01")),
        date_to: Some(day("2026-12-17")),
        longest: false,
    };
    let page = pretend.client.transactions(&uid, &query, None).await;
    let page = page.ok().unwrap();
    assert_eq!(page.transactions.len(), 2);
    let first = page.transactions[0].read.as_ref().unwrap();
    assert_eq!(first.entry_reference.as_deref(), Some("5561990681"));
    assert_eq!(first.amount.amount, "12.30");
    assert_eq!(first.direction, Direction::Out);
    assert_eq!(first.status, TransactionStatus::Booked);
    assert_eq!(first.booking_date, Some(day("2026-12-03")));
    let creditor = first.creditor.as_ref().unwrap();
    assert_eq!(creditor.name.as_deref(), Some("Corner Shop"));
    assert_eq!(
        page.transactions[0].raw["a_field_added_later"]["kept"],
        true
    );

    // One that can't be read keeps what came, and the rest goes on.
    let unreadable = &page.transactions[1];
    assert!(unreadable.read.is_none());
    assert_eq!(unreadable.raw["transaction_amount"]["amount"], "5.00");

    let key = page.continuation_key.as_deref();
    let last = pretend.client.transactions(&uid, &query, key).await;
    let last = last.ok().unwrap();
    assert!(last.continuation_key.is_none());
    let pending = last.transactions[0].read.as_ref().unwrap();
    assert_eq!(pending.direction, Direction::In);
    assert_eq!(pending.status, TransactionStatus::Pending);
    assert_eq!(pending.booking_date, None);

    let path = format!("GET /accounts/{ACCOUNT}/transactions");
    assert_eq!(
        pretend.lines(),
        [
            format!("{path}?date_from=2026-12-01&date_to=2026-12-17"),
            format!(
                "{path}?date_from=2026-12-01&date_to=2026-12-17&continuation_key=next+page%2F2"
            ),
        ]
    );
}

#[tokio::test]
async fn the_first_sync_asks_for_all_there_is() {
    let pretend =
        Pretend::answering(&[(200, r#"{"transactions":[],"continuation_key":""}"#)]).await;
    let query = TransactionQuery {
        longest: true,
        ..TransactionQuery::default()
    };
    let page = pretend
        .client
        .transactions(&AccountUid::new(ACCOUNT), &query, None)
        .await
        .ok()
        .unwrap();
    assert!(page.continuation_key.is_none());
    assert_eq!(
        pretend.lines(),
        [format!(
            "GET /accounts/{ACCOUNT}/transactions?strategy=longest"
        )]
    );
}

#[tokio::test]
async fn errors_say_their_kind_and_nothing_secret() {
    let pretend = Pretend::answering(&[
        (401, fixture!("error-session")),
        (429, fixture!("error-rate-limit")),
        (502, "<html>Bad gateway FI2112345600000785</html>"),
        (
            200,
            r#"{"balances":[{"balance_type":"FI2112345600000785"}]}"#,
        ),
    ])
    .await;
    let uid = AccountUid::new(ACCOUNT);
    for (kind, status) in [
        (ErrorKind::SessionEnded, 401),
        (ErrorKind::RateLimited, 429),
        (ErrorKind::Unavailable, 502),
        (ErrorKind::Unexpected, 200),
    ] {
        let error = pretend.client.balances(&uid).await.err().unwrap();
        assert_eq!((error.kind, error.status), (kind, Some(status)));
        let shown = format!("{error} {error:?}");
        assert!(shown.contains("GET /accounts/{uid}/balances"), "{shown}");
        for secret in [ACCOUNT, SESSION, "FI21"] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }
}

#[tokio::test]
async fn an_api_that_is_not_there_is_unavailable() {
    let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let application = Application::new(APP_ID, &pem(&key)).unwrap();
    let client = EnableBanking::at("http://127.0.0.1:1", application);
    let error = client
        .session(&SessionId::new(SESSION))
        .await
        .err()
        .unwrap();
    assert_eq!((error.kind, error.status), (ErrorKind::Unavailable, None));
    assert!(!error.to_string().contains(SESSION), "{error}");
}

#[test]
fn debug_shows_no_key_and_no_id() {
    let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let pem = pem(&key);
    let application = Application::new(APP_ID, &pem).unwrap();
    assert_eq!(
        format!("{application:?}"),
        format!("Application {{ id: {APP_ID:?}, .. }}")
    );
    assert_eq!(format!("{:?}", SessionId::new(SESSION)), "SessionId(…)");
    assert_eq!(format!("{:?}", AccountUid::new(ACCOUNT)), "AccountUid(…)");
}
