//! The preview's pretend Edenred answers the client as the real one does, so
//! the preview can connect a meal card. No database.

#[allow(dead_code)]
#[path = "../examples/preview_edenred.rs"]
mod preview_edenred;

use preview_edenred::{AGAIN, CODE, DOWN, OTHER, PASSWORD, PIN};
use rahvo_api::{
    edenred::{EdenredApi, ErrorKind, Jar, PinSignIn, Refusal, Secret},
    https,
};

const EMAIL: &str = "alex.doe@example.pt";

async fn api() -> EdenredApi {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!(
        "http://{}/edenred-customer/v2",
        listener.local_addr().unwrap()
    );
    let router = preview_edenred::router();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    EdenredApi::at(https::Client::default(), address)
}

#[tokio::test]
async fn its_login_connects_in_three_steps() {
    let api = api().await;
    let password = Secret::new(PASSWORD);
    let mut jar = Jar::default();
    let challenge = api.sign_in(&mut jar, EMAIL, &password).await.unwrap();
    assert!(!jar.is_empty());
    let token = api
        .confirm(&mut jar, EMAIL, &password, &challenge, &Secret::new(CODE))
        .await
        .unwrap();
    let pin = Secret::new(PIN);
    let remember = api.remember(&mut jar, &token, EMAIL, &pin).await.unwrap();
    let PinSignIn::Token(token) = api
        .sign_in_with_pin(&mut jar, &remember, &pin)
        .await
        .unwrap()
    else {
        panic!("a token");
    };
    let cards = api.cards(&mut jar, &token).await.unwrap();
    let types: Vec<&str> = cards.iter().map(|c| c.product_type.as_str()).collect();
    assert_eq!(types, ["RESTAURANT", "EDUCATION"]);
    assert_eq!(cards[0].number, "5xxx xxxx xxxx 4821");

    // Its movements follow one another, down to what the card holds.
    let answer = api.movements(&mut jar, &token, &cards[0].id).await.unwrap();
    assert_eq!(answer.movements.len(), 60);
    let cents = |value: &serde_json::Value| (value.as_f64().unwrap() * 100.0).round() as i64;
    assert_eq!(
        cents(&answer.movements[0]["balance"]),
        answer.available_minor
    );
    for pair in answer.movements.windows(2) {
        let (newer, older) = (&pair[0], &pair[1]);
        assert_eq!(
            cents(&older["balance"]) + cents(&newer["amount"]),
            cents(&newer["balance"])
        );
    }
}

#[tokio::test]
async fn it_refuses_what_edenred_would() {
    let api = api().await;
    let wrong = api
        .sign_in(&mut Jar::default(), EMAIL, &Secret::new("not it"))
        .await
        .unwrap_err();
    assert_eq!(wrong.kind, ErrorKind::Refused(Refusal::Wrong));

    let password = Secret::new(PASSWORD);
    let mut jar = Jar::default();
    let challenge = api.sign_in(&mut jar, EMAIL, &password).await.unwrap();
    let code = Secret::new(CODE);
    // Without step 1's cookie: 409.
    let lost = api
        .confirm(&mut Jar::default(), EMAIL, &password, &challenge, &code)
        .await
        .unwrap_err();
    assert_eq!(lost.status, Some(409));
    let wrong = api
        .confirm(
            &mut jar,
            EMAIL,
            &password,
            &challenge,
            &Secret::new("000000"),
        )
        .await
        .unwrap_err();
    assert_eq!(wrong.kind, ErrorKind::Refused(Refusal::Wrong));
    let token = api
        .confirm(&mut jar, EMAIL, &password, &challenge, &code)
        .await
        .unwrap();
    let wrong = api
        .remember(&mut jar, &token, EMAIL, &Secret::new("0000"))
        .await
        .unwrap_err();
    assert_eq!(wrong.kind, ErrorKind::Refused(Refusal::Wrong));
}

/// The three steps, up to the `rememberMeToken`.
async fn remember(api: &EdenredApi, jar: &mut Jar, email: &str) -> Secret {
    let password = Secret::new(PASSWORD);
    let challenge = api.sign_in(jar, email, &password).await.unwrap();
    let token = api
        .confirm(jar, email, &password, &challenge, &Secret::new(CODE))
        .await
        .unwrap();
    api.remember(jar, &token, email, &Secret::new(PIN))
        .await
        .unwrap()
}

#[tokio::test]
async fn three_emails_show_what_goes_wrong() {
    let api = api().await;
    let pin = Secret::new(PIN);
    let down = api
        .sign_in(
            &mut Jar::default(),
            &format!("{DOWN}@example.pt"),
            &Secret::new(PASSWORD),
        )
        .await
        .unwrap_err();
    assert_eq!(down.kind, ErrorKind::Unavailable);

    let mut jar = Jar::default();
    let other = remember(&api, &mut jar, &format!("{OTHER}@example.pt")).await;
    let PinSignIn::Token(token) = api.sign_in_with_pin(&mut jar, &other, &pin).await.unwrap()
    else {
        panic!("a token");
    };
    let cards = api.cards(&mut jar, &token).await.unwrap();
    assert_eq!(cards[0].number, "5xxx xxxx xxxx 5570");
    api.movements(&mut jar, &token, &cards[0].id).await.unwrap();

    // Signing in again makes it work once more.
    for _ in 0..2 {
        let mut jar = Jar::default();
        let again = remember(&api, &mut jar, &format!("{AGAIN}@example.pt")).await;
        for asked in [false, false, true] {
            let answer = api.sign_in_with_pin(&mut jar, &again, &pin).await.unwrap();
            assert_eq!(matches!(answer, PinSignIn::Challenge), asked);
        }
    }
}
