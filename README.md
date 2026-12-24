# Jisic

Ji's Shopify app Internal Console. Jisic pulls the events of our Shopify apps from the Partner API, keeps them in SQLite and shows installs, merchants, one-time purchases and subscriptions for any period. It also reads the App Store reviews of our apps and their competitors.

One Rust binary serves the API and the Svelte page.

- [Technical design](https://claude.ai/artifact/Bf8he1tDwSmp7RsvjQqd7P)
- [UI design](https://claude.ai/artifact/4MGgLq27M56gAoppXUH2FZ)
- [Changelog](CHANGELOG.md): what is implemented, compared with the two documents

## Install the tools

- [Rust](https://rustup.rs), stable
- [Node.js](https://nodejs.org/en/download), the current LTS or newer
- [just](https://just.systems/man/en/packages.html)

Then install the packages of the web page:

```sh
just install
```

## Run for development

```sh
just dev
```

Open <http://localhost:5173>. The page reloads when you change it. Restart the command after a change in `rust/`.

On the first start:

1. The server log prints a one-time setup code. The page asks for it and for a new Settings password.
2. The apps in `rust/seed/` are added. The seed is skipped when the database already has apps.
3. Each app needs a Partner API token and a store-info secret. Add them in **Settings > App > Keys**. For tests, you can copy `rust/.env.example` to `rust/.env` and fill it in instead.
4. The full event history is pulled, newest events first. This takes some minutes for each app.
5. The App Store reviews of each app and its competitors are read, one page per second. The first time takes about 20 minutes. Later crawls run once a day and are much shorter.

The database is `rust/data/jisic.db`. It holds the API keys and merchant data, so do not share it. Git ignores it.

## Build and deploy

```sh
just build
```

The result is `rust/target/release/jisic`, one file with the web page inside. See `jisic --help` for the options.

The server listens on `127.0.0.1` only. Put a tunnel or a reverse proxy with HTTPS in front of it to open it from other machines.

The session cookie is `Secure`. Chrome and Firefox accept it on `http://localhost`, but Safari may not.

## Test

| Command | What it runs |
| --- | --- |
| `just test` | Offline tests of the server and the page, and the type check |
| `just test-live` | Tests that call the real APIs with the keys from `rust/.env` |

`rust/tests/fixtures/` has made-up events and the numbers that the old `jisrot` tool gives for them. The counting tests compare Jisic with these numbers.

## Folders

| Folder | Content |
| --- | --- |
| `rust/src/sources/` | Partner API, store-info and App Store clients |
| `rust/src/jobs/` | Sync and crawl jobs |
| `rust/src/counting/` | All counting rules of events |
| `rust/src/reviews/` | All counting rules of reviews |
| `rust/src/api/` | HTTP API |
| `rust/seed/` | Config of each app for the first start |
| `svelte/src/` | Web page |
