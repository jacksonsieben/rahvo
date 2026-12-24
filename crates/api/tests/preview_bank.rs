//! The preview's pretend Enable Banking answers the client as the real one
//! does, so the preview can connect a bank. No database.

#[allow(dead_code)]
#[path = "../examples/preview_bank.rs"]
mod preview_bank;

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use rahvo_api::{
    enable_banking::{
        Access, Application, AuthorizationRequest, BankRef, EnableBanking, Environment, PsuType,
    },
    vault::MasterKey,
};

async fn client() -> EnableBanking {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, preview_bank::router()).await.unwrap() });
    let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let der: Pkcs8V1Der<'_> = key.as_der().unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    EnableBanking::at(
        address,
        Application::new(preview_bank::APP_ID, &pem).unwrap(),
    )
}

#[test]
fn its_master_key_is_one() {
    assert!(MasterKey::parse(&STANDARD.encode(preview_bank::MASTER_KEY)).is_ok());
}

#[tokio::test]
async fn the_preview_bank_lists_banks_and_gives_accounts() {
    let client = client().await;

    let application = client.application().await.unwrap();
    assert!(application.active);
    assert_eq!(application.environment, Environment::Sandbox);

    let banks = client.banks("PT").await.unwrap();
    let names: Vec<_> = banks.iter().map(|bank| bank.name.as_str()).collect();
    assert_eq!(
        names,
        ["Banco Exemplo", "Banco Imaginário", "Caixa Inventada"]
    );
    assert_eq!(client.banks("ES").await.unwrap()[0].country, "ES");

    let started = client
        .authorize(&AuthorizationRequest {
            access: Access {
                valid_until: Utc::now(),
            },
            bank: BankRef {
                name: "Banco Imaginário".to_owned(),
                country: "PT".to_owned(),
            },
            state: "a-state".to_owned(),
            redirect_url: "https://rahvo.example.com/api/connections/callback".to_owned(),
            psu_type: PsuType::Personal,
            language: None,
        })
        .await
        .unwrap();
    assert_eq!(
        started.url,
        "https://rahvo.example.com/preview-bank.html?state=a-state&bank=Banco+Imagin%C3%A1rio"
    );

    let session = client.create_session("preview-allow").await.unwrap();
    assert_eq!(session.accounts.len(), 3);
    assert!(session.access.valid_until > Utc::now());
    let wallet = session.accounts[2].uid.clone().unwrap();
    let currencies: Vec<_> = client
        .balances(&wallet)
        .await
        .unwrap()
        .into_iter()
        .map(|balance| balance.amount.currency)
        .collect();
    assert_eq!(currencies, ["EUR", "USD"]);
    client.delete_session(&session.session_id).await.unwrap();

    // The seeded users' account, and what a renewal can change.
    let main = client.create_session("preview-allow-main").await.unwrap();
    assert_eq!(main.accounts[0].identification_hash, "preview-main");
    let others = client.create_session("preview-allow-others").await.unwrap();
    let same = &session.accounts[0].identification_hash;
    assert_eq!(others.accounts.len(), 2);
    assert_eq!(&others.accounts[0].identification_hash, same);

    let none = client.create_session("preview-allow-none").await.unwrap();
    assert!(none.accounts.is_empty());

    let error = client.create_session("made-up").await.err().unwrap();
    assert_eq!(error.reason.as_deref(), Some("WRONG_AUTH_CODE"));
}
