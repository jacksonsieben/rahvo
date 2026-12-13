# ADR 0001: Rust and Postgres for the API, Svelte and Tauri for the app

- **Status:** accepted (2026-12-13)
- **Context:** VISION principles 6 (fast and light), 7 (self-hosted first) and 8
  (multi-user-ready)

## Context

Rahvo has a server that syncs with banks in the background and answers a JSON
API, and one interface that must run on the web, on Android and on the desktop.
It is built mostly by coding agents working from GitHub issues, so a stack the
agents handle well matters as much as raw performance.

The interface shows lists, a monthly cascade and charts. It needs no SEO and no
server-side rendering.

## Decision

| Part | Stack |
|---|---|
| API | **Rust** with axum, **Postgres** |
| App | **Svelte 5** (runes) with Vite and TypeScript, a single-page app, packaged with **Tauri 2** for Android and desktop |
| Shared logic | A Rust crate with the domain rules (month cascade, salary detection, transfer matching), used by the API and available to the Tauri shell |

- **Rust at both ends.** The Tauri shell is Rust, so the domain crate can run on
  the server and inside the app (for example to recompute the month offline).
  Only the UI is TypeScript, with its types generated from the Rust API types.
- **Light.** No garbage collector and a small memory footprint, which matters to
  people self-hosting on a small machine. Svelte compiles to direct DOM updates
  with a small runtime.
- **Postgres, not SQLite.** A hosted instance serves many users, and month and
  trend queries over years of transactions are its strength.
- **Known ground.** The same stack as Luotsi, so the agents, the CI patterns and
  the Android packaging are already proven.

## Alternatives considered

- **Go API + Expo (React Native).** Native views on mobile, but two languages
  with nothing shared, and Expo apps are a different toolchain from everything
  else in use.
- **Dioxus (Rust UI everywhere).** On Android it also renders in the system
  webview, so it gains nothing over Tauri there; its GPU renderer (Dioxus
  Native / Blitz) is still pre-alpha, its Android support is experimental, and
  its component and chart ecosystem is small.
- **GPUI.** No official Android support (the request was closed as not
  planned), and its web target draws one canvas with no accessibility or text
  selection.

## Consequences

- On Android the interface runs in the system webview. Home-screen widgets and
  rich notifications need native Kotlin plugins through Tauri.
- Self-hosting needs Postgres alongside the API; the compose file ships both.
