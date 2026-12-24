# Rahvo app

The interface: a single-page app in Svelte 5 (runes), Vite and strict
TypeScript, packaged for the desktop with Tauri 2 (Android later). See
[ADR 0001](../docs/adr/0001-stack.md).

For now it is one empty screen that calls the API's `GET /health` and shows
the result.

## Run it

```sh
cd app
npm ci
npm run dev        # http://localhost:5173
```

In development, Vite forwards `/health` and `/api` to the API at
`http://localhost:8080`. Point it elsewhere with `RAHVO_API_URL`:

```sh
RAHVO_API_URL=http://<host>:8080 npm run dev
```

In the image, the API serves `dist/` itself (`RAHVO_WEB_DIR`), so the app and
the API share an origin and need no URL. A web build served from another host
needs the API's URL at build time: `VITE_API_URL=https://<domain> npm run build`.

The desktop and Android apps ask for the server on first run (**Server
address**, which checks `GET /health`) and keep it on the device; the server
pill on **Sign in** changes it. There `VITE_API_URL`, if set, only fills in the
field. The API lets the apps' origins (`tauri://localhost`,
`http(s)://tauri.localhost`) call it. Since their webviews keep no cookie for
another site, the apps sign in with `Rahvo-Client: app` and get their session
as a token in the `Rahvo-Session` header, sent back as `Authorization: Bearer`.
In `npm run tauri dev` the window is on the Vite dev server: give it
`http://localhost:5173`, whose proxy reaches the API.

## Checks

```sh
npm run lint    # ESLint + Prettier
npm run check   # svelte-check (type-check)
npm test        # Vitest
npm run build   # production build in dist/
```

## API types

The TypeScript types in `src/lib/api/generated/` are generated from the Rust
types in [`crates/api-types`](../crates/api-types) by
[ts-rs](https://github.com/Aleph-Alpha/ts-rs). Never edit them by hand: change
the Rust type, then from the repository root run

```sh
cargo test -p api-types
```

and commit the result. CI fails if the committed files differ from what the
Rust types generate.

## Desktop (Tauri 2)

The shell in `src-tauri/` opens the app in a window and, when **Server address**
gets no answer, checks whether the server's certificate is why
(`src/certificate.rs`; its tests: `cargo test` in `src-tauri/`). It needs Rust and the
system webview libraries (on Debian/Ubuntu: `libwebkit2gtk-4.1-dev
libsoup-3.0-dev librsvg2-dev`).

It also sends the notifications of a bank access about to end, 14, 3 and 1 days
before and on the day (`src/lib/notify.ts`): while it is open, or the next time it
opens. Nothing is sent while it is closed.

```sh
npm run tauri dev     # the window, on the Vite dev server
npm run tauri build   # the installers, in src-tauri/target/release/bundle/
```
