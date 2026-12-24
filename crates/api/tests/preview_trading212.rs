//! The preview's pretend Trading 212 answers the client as the real one does, so
//! the preview can connect an account. No database.

#[allow(dead_code)]
#[path = "../examples/preview_trading212.rs"]
mod preview_trading212;

use preview_trading212::{DELETED, INVEST, INVEST_AGAIN, ISA, NO_DIVIDENDS, SECRET};
use rahvo_api::{
    https,
    trading212::{Credentials, ErrorKind, History, Trading212Api},
};
use rahvo_domain::investment::Scope;

async fn address() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/live/api/v0", listener.local_addr().unwrap());
    let router = preview_trading212::router();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

fn with(address: &str, key: &str) -> Trading212Api {
    let credentials = Credentials::new(key, SECRET).unwrap();
    Trading212Api::at(https::Client::default(), address.to_owned(), credentials)
}

#[tokio::test]
async fn its_account_adds_up_and_its_history_ends() {
    let api = with(&address().await, INVEST);
    for scope in Scope::ALL {
        api.allows(scope).await.unwrap();
    }
    let summary = api.summary().await.unwrap();
    assert_eq!(
        summary.cash_minor().unwrap() + summary.invested_minor().unwrap(),
        summary.total_minor().unwrap()
    );
    assert_eq!(api.positions().await.unwrap().len(), 4);

    let (mut next, mut items, mut pages) = (None, 0, 0);
    loop {
        let (page, _) = api
            .history(History::Transactions, next.as_deref())
            .await
            .unwrap();
        items += page.items.len();
        pages += 1;
        next = page.next;
        if next.is_none() {
            break;
        }
    }
    assert_eq!((pages, items), (3, 134));
}

#[tokio::test]
async fn each_key_shows_its_own_state() {
    let address = address().await;
    let number = async |key| with(&address, key).summary().await.unwrap().id;
    assert_eq!(number(INVEST).await, number(INVEST_AGAIN).await);
    assert_ne!(number(INVEST).await, number(ISA).await);

    let lacking = with(&address, NO_DIVIDENDS).allows(Scope::Dividends).await;
    assert_eq!(
        lacking.unwrap_err().kind,
        ErrorKind::Missing(Scope::Dividends)
    );
    let unknown = with(&address, "another-key").summary().await;
    assert_eq!(unknown.unwrap_err().kind, ErrorKind::KeyRefused);

    let deleted = with(&address, DELETED);
    deleted.allows(Scope::Transactions).await.unwrap();
    let read = deleted.history(History::Transactions, None).await;
    assert_eq!(read.err().unwrap().kind, ErrorKind::KeyRefused);
}
