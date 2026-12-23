//! A pretend Trading 212, so a preview can show connecting an investment account
//! without a real one. Only the Dockerfile's `preview` target has it; never put
//! it on a real server.
//!
//! The keys below are the ones it knows, all with the secret [`SECRET`]; any
//! other is refused. The account and its amounts are invented; its days are
//! counted back from today, and what it is worth moves a few cents a minute.
//! Pages of a history take a moment, so the first sync can be watched.
//!
//! Listens on [`LISTEN`], inside the container only.

use std::{collections::HashMap, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, Query},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Days, Utc};
use serde_json::{Value, json};

pub const LISTEN: &str = "127.0.0.1:8083";

/// None of these is a secret: they open the invented accounts here.
pub const SECRET: &str = "preview-secret";
pub const INVEST: &str = "preview-invest-7Q2F";
/// A second key of the same account, to replace the first with.
pub const INVEST_AGAIN: &str = "preview-invest-again-41KD";
/// The key of another account.
pub const ISA: &str = "preview-isa-88ZZ";
/// A key without the permission History → Dividends.
pub const NO_DIVIDENDS: &str = "preview-no-dividends-3MNP";
/// A key that passes the check and is refused at the first sync.
pub const DELETED: &str = "preview-deleted-9XYZ";

/// How long a page of a history takes.
const PAGE_TAKES: Duration = Duration::from_millis(1200);

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind(LISTEN)
        .await
        .expect("the preview broker's port is free");
    axum::serve(listener, router())
        .await
        .expect("the preview broker runs");
}

/// The part of the API that Rahvo calls, under `/live` and `/demo`.
pub fn router() -> Router {
    Router::new().route("/{environment}/api/v0/equity/{*endpoint}", get(answer))
}

fn key_of(headers: &HeaderMap) -> Option<String> {
    let pair = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let pair = STANDARD.decode(pair.strip_prefix("Basic ")?).ok()?;
    let pair = String::from_utf8(pair).ok()?;
    let (key, secret) = pair.split_once(':')?;
    (secret == SECRET).then(|| key.to_owned())
}

async fn answer(
    Path((_, endpoint)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let key = key_of(&headers);
    let account = match key.as_deref() {
        Some(INVEST | INVEST_AGAIN) => 7_000_001,
        Some(ISA) => 7_000_002,
        Some(NO_DIVIDENDS) => 7_000_003,
        Some(DELETED) => 7_000_004,
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    };
    let number = |name: &str| query.get(name).and_then(|n| n.parse::<usize>().ok());
    let limit = number("limit").unwrap_or(20).clamp(1, 50);
    let reading = endpoint.starts_with("history/") && limit > 1;
    if reading && key.as_deref() == Some(DELETED) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if endpoint == "history/dividends" && key.as_deref() == Some(NO_DIVIDENDS) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let items = match endpoint.as_str() {
        "account/summary" => return Json(summary(account)).into_response(),
        "positions" => return Json(json!(positions())).into_response(),
        "metadata/instruments" => return Json(json!([])).into_response(),
        "history/transactions" => transactions(),
        "history/dividends" => dividends(),
        "history/orders" => orders(),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    if reading {
        tokio::time::sleep(PAGE_TAKES).await;
    }
    let from = number("cursor").unwrap_or(0);
    let page: Vec<_> = items.iter().skip(from).take(limit).collect();
    let next = (from + limit < items.len()).then(|| {
        format!(
            "/api/v0/equity/{endpoint}?limit={limit}&cursor={}",
            from + limit
        )
    });
    Json(json!({ "items": page, "nextPagePath": next })).into_response()
}

fn ago(days: u64) -> DateTime<Utc> {
    let day = Utc::now().date_naive() - Days::new(days);
    day.and_hms_opt(10, 0, 0).expect("a time of day").and_utc()
}

/// An amount of cents as Trading 212 writes it.
fn money(cents: i64) -> Value {
    serde_json::from_str(&format!("{}.{:02}", cents / 100, cents % 100)).expect("a number")
}

struct Holding {
    ticker: &'static str,
    isin: &'static str,
    name: &'static str,
    currency: &'static str,
    quantity: f64,
    price: f64,
    value: i64,
    cost: i64,
}

/// Names and ISINs are public; the quantities and amounts are made up.
const HOLDINGS: [Holding; 4] = [
    Holding {
        ticker: "VWRLa_EQ",
        isin: "IE00B3RBWM25",
        name: "Vanguard FTSE All-World",
        currency: "EUR",
        quantity: 37.32,
        price: 135.504,
        value: 505_701,
        cost: 472_000,
    },
    Holding {
        ticker: "EIMIa_EQ",
        isin: "IE00BKM4GZ66",
        name: "iShares Core MSCI EM IMI",
        currency: "EUR",
        quantity: 48.7,
        price: 35.497,
        value: 172_868,
        cost: 165_000,
    },
    Holding {
        ticker: "AAPL_US_EQ",
        isin: "US0378331005",
        name: "Apple",
        currency: "USD",
        quantity: 3.5,
        price: 228.8,
        value: 75_639,
        cost: 71_240,
    },
    Holding {
        ticker: "O_US_EQ",
        isin: "US7561091049",
        name: "Realty Income",
        currency: "USD",
        quantity: 12.4,
        price: 56.03,
        value: 65_620,
        cost: 67_110,
    },
];
const CASH: i64 = 14_235;

/// The first holding's value moves with the minute.
fn value_of(index: usize) -> i64 {
    let moved = if index == 0 {
        Utc::now().timestamp() / 60 % 90
    } else {
        0
    };
    HOLDINGS[index].value + moved
}

fn summary(account: i64) -> Value {
    let invested: i64 = (0..HOLDINGS.len()).map(value_of).sum();
    let cost: i64 = HOLDINGS.iter().map(|holding| holding.cost).sum();
    json!({
        "id": account,
        "currency": "EUR",
        "totalValue": money(invested + CASH),
        "cash": { "availableToTrade": money(CASH), "inPies": 0, "reservedForOrders": 0 },
        "investments": { "currentValue": money(invested), "totalCost": money(cost),
                         "realizedProfitLoss": 0, "unrealizedProfitLoss": money(invested - cost) },
    })
}

fn instrument(holding: &Holding) -> Value {
    json!({ "ticker": holding.ticker, "isin": holding.isin, "name": holding.name,
            "currency": holding.currency })
}

fn positions() -> Vec<Value> {
    HOLDINGS
        .iter()
        .enumerate()
        .map(|(index, holding)| {
            json!({
                "instrument": instrument(holding),
                "quantity": holding.quantity,
                "quantityAvailableForTrading": holding.quantity,
                "quantityInPies": 0,
                "currentPrice": holding.price,
                "averagePricePaid": holding.price,
                "createdAt": ago(300),
                "walletImpact": { "currency": "EUR", "currentValue": money(value_of(index)),
                                  "totalCost": money(holding.cost), "fxImpact": null,
                                  "unrealizedProfitLoss": 0 },
            })
        })
        .collect()
}

/// A deposit a month and interest every third day for a year: three pages.
fn transactions() -> Vec<Value> {
    let item = |kind: &str, days: u64, cents: i64| {
        json!({ "type": kind, "amount": money(cents), "currency": "EUR",
                "dateTime": ago(days), "reference": format!("preview-{kind}-{days}") })
    };
    let mut items: Vec<(u64, Value)> = (1..=120)
        .map(|n| (n * 3, item("INTEREST_ON_FREE_CASH", n * 3, 41)))
        .chain((0..12).map(|n| (n * 30 + 7, item("DEPOSIT", n * 30 + 7, 10_000))))
        .chain([
            (150, item("WITHDRAW", 150, 25_000)),
            (362, item("DEPOSIT", 362, 500_000)),
        ])
        .collect();
    items.sort_by_key(|(days, _)| *days);
    items.into_iter().map(|(_, item)| item).collect()
}

fn dividends() -> Vec<Value> {
    [(5, 0, 1_847), (12, 3, 221), (43, 3, 219), (96, 0, 1_702)]
        .map(|(days, index, cents)| {
            let holding: &Holding = &HOLDINGS[index];
            json!({
                "type": "ORDINARY", "amount": money(cents), "currency": "EUR",
                "grossAmountPerShare": 0.26, "quantity": holding.quantity,
                "paidOn": ago(days), "reference": format!("preview-dividend-{days}"),
                "ticker": holding.ticker, "tickerCurrency": holding.currency,
                "instrument": instrument(holding),
            })
        })
        .into()
}

fn orders() -> Vec<Value> {
    HOLDINGS
        .iter()
        .enumerate()
        .map(|(index, holding)| {
            let days = 300 + index as u64;
            json!({
                "order": { "id": 9_000 + index, "side": "BUY", "status": "FILLED",
                           "ticker": holding.ticker, "createdAt": ago(days),
                           "instrument": instrument(holding) },
                "fill": { "id": 5_000 + index, "type": "TRADE", "price": holding.price,
                          "quantity": holding.quantity, "filledAt": ago(days),
                          "tradingMethod": "TOTV",
                          "walletImpact": { "currency": "EUR", "netValue": money(holding.cost),
                                            "fxRate": 1, "realisedProfitLoss": 0, "taxes": [] } },
            })
        })
        .collect()
}
