//! The European Central Bank's reference rates (docs/spec/03-transfers.md,
//! "Amounts across currencies"), only to tell whether two amounts in different
//! currencies can be one movement.
//!
//! The server fetches the ECB's public files, the same for everybody: nothing
//! about a user is sent. It does so only while somebody has accounts in more than
//! one currency.

use std::time::{Duration, Instant};

use axum::{
    body::Bytes,
    http::{HeaderMap, Method},
};
use chrono::{Days, NaiveDate, Utc};
use rahvo_domain::{sync::FIRST_DAYS, transfer::rates::Rate};
use sqlx::PgPool;

use crate::https::{Answer, Call, Client};

const ECB: &str = "https://www.ecb.europa.eu/stats/eurofxref";
/// The last 90 days, and every day since 1999 (some 8 MB).
const RECENT: &str = "eurofxref-hist-90d.xml";
const ALL: &str = "eurofxref-hist.xml";
/// The recent file is enough while the last rate stored is younger than this.
const RECENT_DAYS: u64 = 80;
/// How far back rates are kept: what a first sync brings, and some days more.
const KEPT_DAYS: u64 = FIRST_DAYS + 30;
const MAX_BODY: usize = 32 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);
/// The ECB publishes once a working day, in the afternoon.
const FETCH_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How often the server looks whether anybody needs rates.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// The users with accounts in more than one currency.
const NEEDED_BY: &str = "SELECT user_id FROM accounts GROUP BY user_id
                         HAVING count(DISTINCT currency) > 1";

/// Keeps the rates up to date for as long as the server runs.
pub fn schedule(pool: PgPool) {
    tokio::spawn(async move {
        let client = Client::default();
        let mut tick = tokio::time::interval(LOOK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut tried: Option<Instant> = None;
        loop {
            tick.tick().await;
            if tried.is_some_and(|at| at.elapsed() < FETCH_EVERY) {
                continue;
            }
            match update(&pool, &client, ECB).await {
                Ok(None) => {}
                Ok(Some(new)) => {
                    tried = Some(Instant::now());
                    tracing::info!("the ECB's reference rates: {new} new");
                }
                Err(error) => {
                    tried = Some(Instant::now());
                    tracing::warn!("cannot get the ECB's reference rates: {error}");
                }
            }
        }
    });
}

/// Fetches what is missing from `base` and has the transfers that may need it
/// worked out again. `None` when nobody needs rates or today's are here.
pub async fn update(pool: &PgPool, client: &Client, base: &str) -> Result<Option<u64>, String> {
    let failed = |error: sqlx::Error| error.to_string();
    let today = Utc::now().date_naive();
    let needed: bool = sqlx::query_scalar(&format!("SELECT EXISTS ({NEEDED_BY})"))
        .fetch_one(pool)
        .await
        .map_err(failed)?;
    let latest: Option<NaiveDate> = sqlx::query_scalar("SELECT max(day) FROM reference_rates")
        .fetch_one(pool)
        .await
        .map_err(failed)?;
    if !needed || latest.is_some_and(|day| day >= today) {
        return Ok(None);
    }
    let file = match latest {
        Some(day) if day >= today - Days::new(RECENT_DAYS) => RECENT,
        _ => ALL,
    };
    let url = format!("{base}/{file}");
    let Answer { status, body, .. } = client
        .call(Call {
            method: Method::GET,
            url: &url,
            headers: HeaderMap::new(),
            body: Bytes::new(),
            timeout: TIMEOUT,
            max_body: MAX_BODY,
        })
        .await
        .map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!("{file} answered {status}"));
    }
    let text = std::str::from_utf8(&body).map_err(|_| format!("{file} is not text"))?;
    let oldest = today - Days::new(KEPT_DAYS);
    let rates: Vec<_> = parse(text)
        .into_iter()
        .filter(|(day, _, _)| *day >= oldest)
        .collect();
    if rates.is_empty() {
        return Err(format!("{file} has no rates"));
    }

    let mut db = pool.begin().await.map_err(failed)?;
    let new = sqlx::query(
        "INSERT INTO reference_rates (day, currency, per_euro_billionths)
         SELECT * FROM unnest($1::date[], $2::text[], $3::bigint[])
         ON CONFLICT (day, currency) DO NOTHING",
    )
    .bind(rates.iter().map(|(day, _, _)| *day).collect::<Vec<_>>())
    .bind(
        rates
            .iter()
            .map(|(_, currency, _)| *currency)
            .collect::<Vec<_>>(),
    )
    .bind(
        rates
            .iter()
            .map(|(_, _, rate)| rate.billionths())
            .collect::<Vec<_>>(),
    )
    .execute(&mut *db)
    .await
    .map_err(failed)?
    .rows_affected();
    if new > 0 {
        // Without a pass, `transfers::schedule` works them out again.
        sqlx::query(&format!(
            "DELETE FROM transfer_passes WHERE user_id IN ({NEEDED_BY})"
        ))
        .execute(&mut *db)
        .await
        .map_err(failed)?;
    }
    db.commit().await.map_err(failed)?;
    Ok(Some(new))
}

/// What the ECB's file says: `<Cube time="…">` for each day, with a
/// `<Cube currency="…" rate="…"/>` for each currency in it. A rate that can't be
/// read is left out.
fn parse(xml: &str) -> Vec<(NaiveDate, &str, Rate)> {
    let mut day = None;
    let mut rates = Vec::new();
    for tag in xml.split('<').filter(|tag| tag.starts_with("Cube")) {
        if let Some(time) = attribute(tag, "time") {
            day = time.parse().ok();
        } else if let (Some(day), Some(currency), Some(rate)) = (
            day,
            attribute(tag, "currency"),
            attribute(tag, "rate").and_then(Rate::parse),
        ) && currency.len() == 3
            && currency.bytes().all(|b| b.is_ascii_uppercase())
        {
            rates.push((day, currency, rate));
        }
    }
    rates
}

/// The value of ` name="…"` in a tag, in either kind of quotes.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let after = tag
        .split_once(&format!(" {name}="))
        .map(|(_, after)| after)?;
    let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    after[1..].split_once(quote).map(|(value, _)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ecb_file_is_read_by_day() {
        // As the ECB writes it; the figures are invented.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><gesmes:Envelope xmlns:gesmes="http://www.gesmes.org/xml/2002-08-01"><gesmes:subject>Reference rates</gesmes:subject><Cube><Cube time="2026-12-22"><Cube currency="USD" rate="1.1"/><Cube currency="JPY" rate="170"/><Cube currency="ISK" rate="N/A"/></Cube><Cube time='2026-12-21'><Cube currency='USD' rate='1.2'/></Cube></Cube></gesmes:Envelope>"#;
        let day = |day: &str| day.parse::<NaiveDate>().unwrap();
        let rate = |text| Rate::parse(text).unwrap();
        assert_eq!(
            parse(xml),
            [
                (day("2026-12-22"), "USD", rate("1.1")),
                (day("2026-12-22"), "JPY", rate("170")),
                (day("2026-12-21"), "USD", rate("1.2")),
            ]
        );
        assert_eq!(parse("<html>Not found</html>"), []);
    }
}
