//! A pretend mail server, so a preview can show confirming an email without
//! sending one. Only the Dockerfile's `preview` target has it; never put it on a
//! real server.
//!
//! It takes every message over plain SMTP on [`LISTEN`], inside the container
//! only, and delivers none: it writes the newest ones to `index.html` in the
//! folder it is given, which the API serves as `/preview-mailbox/`. Whoever opens
//! the preview reads the code there.
//!
//! ```sh
//! preview-mailbox /usr/share/rahvo/web/preview-mailbox
//! ```

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::Mutex,
};

pub const LISTEN: &str = "127.0.0.1:2525";

/// How many messages the page keeps, newest first.
const KEPT: usize = 30;
/// The most a message may hold: the codes are a few hundred bytes.
const MOST: usize = 256 * 1024;

/// One message as the page shows it.
struct Mail {
    at: String,
    to: String,
    subject: String,
    text: String,
}

#[tokio::main]
async fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: preview-mailbox <folder to write index.html in>"),
    );
    std::fs::create_dir_all(&dir).expect("the mailbox folder");
    let mails = Arc::new(Mutex::new(Vec::<Mail>::new()));
    write_page(&dir, &[]).expect("the mailbox page");
    let listener = TcpListener::bind(LISTEN).await.expect("the mailbox port");
    eprintln!(
        "preview-mailbox: listening on {LISTEN}, writing {}",
        dir.display()
    );
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let (dir, mails) = (dir.clone(), mails.clone());
        tokio::spawn(async move {
            if let Err(error) = session(stream, &dir, &mails).await {
                eprintln!("preview-mailbox: {error}");
            }
        });
    }
}

/// One SMTP conversation: as little of RFC 5321 as lettre needs.
async fn session(stream: TcpStream, dir: &Path, mails: &Mutex<Vec<Mail>>) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read);
    write.write_all(b"220 preview-mailbox ESMTP\r\n").await?;
    let mut line = String::new();
    loop {
        line.clear();
        if lines.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let verb = line.trim_end().to_ascii_uppercase();
        let answer: &[u8] = if verb.starts_with("EHLO") {
            b"250-preview-mailbox\r\n250 8BITMIME\r\n"
        } else if verb.starts_with("HELO")
            || verb.starts_with("MAIL")
            || verb.starts_with("RCPT")
            || verb.starts_with("RSET")
            || verb.starts_with("NOOP")
        {
            b"250 OK\r\n"
        } else if verb == "DATA" {
            write.write_all(b"354 End with <CRLF>.<CRLF>\r\n").await?;
            let mut data = String::new();
            loop {
                line.clear();
                if lines.read_line(&mut line).await? == 0 {
                    return Ok(());
                }
                if line == ".\r\n" || line == ".\n" {
                    break;
                }
                if data.len() < MOST {
                    // A line starting with a dot had one added (RFC 5321, 4.5.2).
                    data.push_str(line.strip_prefix('.').unwrap_or(&line));
                }
            }
            let mut kept = mails.lock().await;
            kept.insert(0, parse(&data));
            kept.truncate(KEPT);
            write_page(dir, &kept)?;
            b"250 OK: kept, not delivered\r\n"
        } else if verb == "QUIT" {
            write.write_all(b"221 Bye\r\n").await?;
            return Ok(());
        } else {
            b"502 Not here\r\n"
        };
        write.write_all(answer).await?;
    }
}

/// The headers the page shows, and the text, decoded.
fn parse(data: &str) -> Mail {
    let data = data.replace("\r\n", "\n");
    let (head, body) = data.split_once("\n\n").unwrap_or((&data, ""));
    // Folded headers continue on lines that start with white space.
    let head = head.replace("\n ", " ").replace("\n\t", " ");
    let header = |name: &str| {
        head.lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case(name)
                    .then(|| value.trim().to_owned())
            })
            .unwrap_or_default()
    };
    let encoding = header("Content-Transfer-Encoding").to_ascii_lowercase();
    let text = match encoding.as_str() {
        "base64" => {
            let joined: String = body.split_whitespace().collect();
            String::from_utf8_lossy(&STANDARD.decode(joined).unwrap_or_default()).into_owned()
        }
        "quoted-printable" => quoted_printable(body, false),
        _ => body.to_owned(),
    };
    Mail {
        at: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        to: header("To"),
        subject: encoded_words(&header("Subject")),
        text,
    }
}

/// `=C3=A9` to bytes, and a soft line break (`=` at the end) to nothing. In a
/// header (`underscore`), `_` is a space.
fn quoted_printable(text: &str, underscore: bool) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let raw = text.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'=' if raw.get(i + 1) == Some(&b'\n') => i += 2,
            b'=' if i + 2 < raw.len() => {
                let hex = std::str::from_utf8(&raw[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => bytes.push(byte),
                    Err(_) => bytes.extend_from_slice(&raw[i..i + 3]),
                }
                i += 3;
            }
            b'_' if underscore => {
                bytes.push(b' ');
                i += 1;
            }
            byte => {
                bytes.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// RFC 2047's `=?utf-8?b?…?=` and `=?utf-8?q?…?=`, which a subject outside
/// ASCII comes in.
fn encoded_words(value: &str) -> String {
    let mut out = String::new();
    let mut last_encoded = false;
    for word in value.split_whitespace() {
        let decoded = word
            .strip_prefix("=?")
            .and_then(|rest| rest.strip_suffix("?="))
            .and_then(|inner| {
                let mut parts = inner.splitn(3, '?');
                let (_charset, kind, text) = (parts.next()?, parts.next()?, parts.next()?);
                match kind.to_ascii_lowercase().as_str() {
                    "b" => STANDARD
                        .decode(text)
                        .ok()
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
                    "q" => Some(quoted_printable(text, true)),
                    _ => None,
                }
            });
        // White space between two encoded words is not part of the text.
        if !out.is_empty() && !(last_encoded && decoded.is_some()) {
            out.push(' ');
        }
        last_encoded = decoded.is_some();
        out.push_str(decoded.as_deref().unwrap_or(word));
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Written whole to a file beside it, then moved, so a reader never sees half.
fn write_page(dir: &Path, mails: &[Mail]) -> std::io::Result<()> {
    let mut items = String::new();
    for mail in mails {
        items.push_str(&format!(
            "<article><p class=\"meta\">{} · to {}</p><h2>{}</h2><pre>{}</pre></article>\n",
            escape(&mail.at),
            escape(&mail.to),
            escape(&mail.subject),
            escape(&mail.text),
        ));
    }
    if mails.is_empty() {
        items.push_str("<p>No email yet. Create an account, or ask for a code, then reload.</p>");
    }
    let page = format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<meta name=\"robots\" content=\"noindex\">\
<title>Preview mailbox · Rahvo</title><style>\
body{{font:16px/1.5 system-ui,sans-serif;max-width:640px;margin:2rem auto;padding:0 1rem;color:#1d1d1b}}\
article{{border:1px solid #ddd;border-radius:12px;padding:1rem;margin:1rem 0}}\
h2{{font-size:1.1rem;margin:.25rem 0}}.meta{{color:#666;font-size:.875rem;margin:0}}\
pre{{white-space:pre-wrap;font:inherit}}</style></head><body>\
<h1>Preview mailbox</h1><p>What this preview “sent”, newest first: nothing here left \
the container. Reload to see new messages.</p>\n{items}</body></html>\n"
    );
    let next = dir.join(".index.html.new");
    std::fs::write(&next, page)?;
    std::fs::rename(next, dir.join("index.html"))
}
