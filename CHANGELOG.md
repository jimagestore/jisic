# Changelog

What Jisic has implemented, compared with its two design documents. Read this file before you change code, and update it in the same commit as the change.

## Implemented versions

| Document | Implemented version | Where the version is |
| --- | --- | --- |
| [Technical design](https://claude.ai/artifact/Bf8he1tDwSmp7RsvjQqd7P), tab Events Analytics | rev 315 | `rev` of the `<doc>` element |
| Technical design, tab Reviews Analytics | rev 69 | The same, each tab has its own |
| [UI design](https://claude.ai/artifact/4MGgLq27M56gAoppXUH2FZ) | 1798098052-db19 | `version` of the artifact |

Last checked against the code: 2026-12-24.

"Implemented version" means that every change up to that version is in the code or is listed under [Not implemented](#not-implemented) or [Differences from the documents](#differences-from-the-documents).

## How to use this file

### Before you code

1. Read both documents and compare their versions with the table above.
2. If the technical design is newer, find the blocks with a `rev` above the implemented one. A block without a `rev` has the same `rev` as the block before it. Removed text has no block of its own, so also compare the changed sections with the code.
3. If the UI design is newer, compare the `sha256` of its files with [UI design files](#ui-design-files). Read the files that differ, are new or are gone. The rules for layout and charts are in the notes of `canvas.json`.
4. Read the sections below. They tell you what is missing on purpose.
5. The new work is the changed parts plus what the user asks for. Do not build an item from "Not implemented" unless the user asks for it.

### After you code

1. Update the status tables, "Not implemented" and "Differences from the documents".
2. Add an entry at the top of [History](#history).
3. Raise the implemented version only when all changes up to that version are covered. If only a part is done, keep the old version and list what is left under "Not implemented".
4. If the UI design version changes, replace the hashes in "UI design files".

This repository is public. Do not write keys, shop domains, emails or real numbers here.

## Status: technical design

| Section | Status | Code |
| --- | --- | --- |
| 1. Business metrics | Done | `rust/src/counting/stats.rs` |
| 2. Counting logic: two steps, plan and cycle changes, free plans, regex case, chart | Done | `rust/src/counting/`, `rust/src/apps.rs` |
| 3. Server: raw events in the DB, sync, store-info, events in RAM | Done | `rust/src/jobs/`, `rust/src/sources/`, `rust/src/store.rs` |
| 3. Client | Done | `svelte/src/` |
| 3. Settings: apps, config, keys, passwords, audit log | Done | `rust/src/apps.rs`, `rust/src/secrets.rs`, `rust/src/auth.rs`, `rust/src/api/settings.rs` |
| `api/refresh.rs`: Refresh data and live progress, for events and reviews | Done | `rust/src/api/refresh.rs`, `rust/src/jobs/mod.rs`, `rust/src/state.rs` |
| `paid_rate`, `shop_name` of events, warnings only for the Settings password (rev 246 to 285) | Done | `rust/src/counting/`, `rust/src/db/events.rs`, `rust/src/api/meta.rs`, `rust/src/api/warnings.rs` |
| 4 and 5. Expected size and measured speed | Information only | |
| 6 and 6.1. Folders and files | Done. Some helper files are not in the document | |
| 7. Open questions | The temporary choices of the document are used, see below | |

## Status: Reviews Analytics

| Section | Status | Code |
| --- | --- | --- |
| 1. Review pages of the App Store | Done. The HTTP client of the server can read them, which was the open question of section 6 | `rust/src/sources/app_store.rs` |
| 2. Report, competitors, parts for the Settings password | Done | `rust/src/api/reviews.rs`, `svelte/src/lib/components/ReviewsPage.svelte` |
| 2.4. Later: match with merchants, alerts, more numbers | Not implemented, see below | |
| 4. Counting, reasons for bad reviews | Done | `rust/src/reviews/` |
| 5.1. Crawl: daily, quick read, weekly full read, retries | Done | `rust/src/jobs/crawl_app_store.rs` |
| 5.2. Tables | Done | `rust/migrations/0002_reviews.sql`, `rust/src/db/reviews.rs` |
| 5.4. API | Done | `rust/src/api/reviews.rs`, `rust/src/api/meta.rs`, `rust/src/api/settings.rs` |
| 5.5. Settings: handles, competitors, reasons, picking reasons | Done | `rust/src/apps.rs`, `ReviewsForm`, `BadReviewList` |
| 5.6. Refresh data and progress | Done | `rust/src/api/refresh.rs`, `rust/src/state.rs`, `svelte/src/lib/syncView.ts` |

## Status: UI design

| Screens | Status | Code in `svelte/src/lib/components/` |
| --- | --- | --- |
| App events: `Main*`, `Chart*`, `ReportStates` | Done | `ReportPage`, `NumberCard`, `Delta`, `StatCards`, `OneTimeCards`, `PlanTable`, `PlanChanges`, `UnitTable`, `TrendChart`, `ChartCard`, `ChartPlot`, `WarningsTable` |
| Reviews: `Reviews*` | Done | `ReviewsPage`, `ReviewsChart`, `StarGroup`, `BadReviews` |
| Date range, group and app pickers: `MainPicker*`, `Pop*` | Done | `IntervalPicker`, `GroupPicker`, `AppPicker`, `Popup`, `../interval.ts` |
| Refresh button and Sync block: `RefreshStates` | Done | `RefreshButton`, `Sidebar`, `../syncView.ts`, `../progress.svelte.ts` |
| Layout: sidebar and 32px margins from a window of 800px. Everything else changes at a content width of 560px and 704px | Done, Settings included | `../../app.css`, `../layout.svelte.ts` |
| Sidebar and menu: `Sidebar`, `Main*Menu` | Done | `Sidebar`, `../../App.svelte` |
| Sign in and first setup: `Login*` | Done | `LoginForm` |
| Settings: `Set*` | Done | `SettingsPage`, `GeneralSettings`, `AppList`, `AppForm`, `AppPage`, `ConfigEditor`, `UnitTable`, `ReviewsForm`, `BadReviewList`, `../appStore.svelte.ts`, `KeysForm`, `DangerZone` |
| `Earnings`, `Traffic` | Not implemented | Shown as "Coming soon" in `Sidebar` |

## Not implemented

| Item | Document | Note |
| --- | --- | --- |
| Changes of the UI design after 1798098052-db19, other than the removed config versions | UI design 1798100742-83d9, for example the menu and Close buttons of 32px | Not compared with the code yet, so the implemented version above stays |
| Match reviews with merchants | Reviews Analytics 2.4 | `shop_name` is saved for new events. Events pulled before that column existed have none, see [Differences](#differences-from-the-documents) |
| Alert for a new bad review, suggestions inside 5★ reviews | Reviews Analytics 2.4 | |
| Other numbers: reply rate, themes, countries and so on | Reviews Analytics 2.4 | The data is saved |
| Earnings and Traffic pages | UI design, page "Future" | No API or data source yet |
| Better count of old uninstalls | Section 7 | Counted like jisrot. The proposed fix is not applied |
| New and lost subs from `charge.id` | Section 7 | Uses the plan of the last activation and the first cancel, like jisrot |
| `paid_growth`, `all_new_sub`, `all_canceled_sub` of jisrot | Section 7 | Left out, no decision yet |
| Plan patterns that depend on the date | Section 7 | One charge name belongs to one plan at all times |
| Import of old CSV exports, for missing history or emails | Section 7 | Shops that left before the first sync have no email, so internal ones among them are counted |
| Choice of the tunnel | Section 7 | The server listens on `127.0.0.1` only |

## Differences from the documents

The code does these things on purpose. Do not "fix" them to match the document without asking the user.

| Topic | Document | Code |
| --- | --- | --- |
| Canceled subscription | Does not say what happens to later events | Only a new activation counts. Shopify still sends freeze and unfreeze for canceled subscriptions, and these are ignored |
| Merchant leaves and returns with another subscription in one period | Section 2: one lost and one new. Section 6.1: the difference, which is 0 | Follows section 2 |
| Saving the sync position | After every page | With the last page of a range. A restart fetches the range again, which is safe |
| Order in one sync round | Events, store-info, then refresh | Events, refresh, then store-info in small batches, so that numbers show earlier |
| Partner API page size | Try 250 | 100. The API refuses more |
| Live progress | Server-Sent Events only | When no message arrives in 4 seconds, the page asks `/api/progress` for JSON every 2 to 15 seconds. Cloudflare quick tunnels hold streams back |
| Refresh request | Sent to the job through a channel | Stored as state `queued`, then the job is woken up. The effect is the same |
| Emails in one refresh | All | Up to 250 shops, or 50 while history loads. The rest follows in the background |
| Last 90 days grouped by week | 13 columns | 14 when the range touches 14 calendar weeks |
| Check of App Store handles | A handle with an error cannot be saved | It can be saved when the App Store does not answer. An unknown handle cannot |
| Help text of Plans | "Price 0 = free plan, not counted as a sub." | Also says "Monthly price." |
| Price column in Settings | Cuts prices such as 19.99 | A bit wider |
| Key fields | Password fields | Also have a button that shows the typed key. Saved keys are never shown |
| Failed key test | Shows the result | Also shows the raw answer of the API |

| "No new data" after a refresh | UI design: the button can be used. Technical design: locked for one minute | Shows the text and locks the button, or the server would refuse the click |
| Badges of a new app | "History back to" and "Getting" a month | Before the first month is in, there is no month to name, so it says "Getting the last month…" |
| `shop_name` of events | A column in `0001_init.sql` | Added in `0002_reviews.sql`, because a DB that exists cannot run a changed `0001`. Old rows stay empty: only a new DB gets the names of the whole history |
| `app_configs` | Listed under `0001_init.sql` | Made again in `0003_one_config.sql`, because a DB that exists cannot run a changed `0001` |
| `store_crawls` | No column for the kind of read | Also has `full_read`, to know when the last weekly full read was |
| `crawled_at` of reviews | Last crawl | Last crawl of the app or any competitor, and null until the app itself was read. The page then reloads after each of them |
| `list_note` | One reason | Also names competitors with an incomplete list |
| `usage_text` of a review | Not mentioned | A change of it alone is saved, but not written to `review_changes` |
| A crawl that fails | Try again after 1 hour, 3 times a day, when the numbers do not match | The same for other errors, such as 404. When the App Store refuses us, all scheduled crawls wait |
| Code of a new bad review reason | Made when it is added | Random and made by the server, so that a new reason never gets the picks of a deleted one |
| "Other" in the reasons | Sorted by count | Always last |

## History

Newest first. Each entry says what changed, and which document versions it covers.

### 2026-12-24: Tooltips are no longer cut off

- The text next to Rate ran out of its box on one line. It now wraps like the other tooltips
- Near the sidebar or the right side, a tooltip moves to stay inside the content

### 2026-12-24: The page no longer scrolls past its end

- Hidden labels for screen readers stay inside the scroll area. They made the document longer than the window, so the sidebar could be scrolled away

### 2026-12-24: Last 7 days is the default period

Events Analytics rev 315. The screens of the UI design still show 30 days as an example.

- App events and Reviews open with Last 7 days instead of Last 30 days

### 2026-12-24: Last 7, 30 and 90 days end yesterday

Events Analytics rev 314. The UI design does not say which days a preset covers.

- Today is not over yet, so it made the comparison with the previous period and the last chart column look too low. This also changes the default period, Last 30 days
- This year and 2 years still run up to today, and today can be picked in the calendar

### 2026-12-24: One config for each app, without versions

Events Analytics rev 314, Reviews Analytics rev 69, UI design 1798101789-f697 (only this change of it).

- Saving replaces the config. The list of versions, Restore and `POST /api/settings/apps/{code}/rollback/{version}` are gone, and the button says Save
- `0003_one_config.sql` keeps the active config of each app and deletes the older ones. Older builds cannot open the DB after it
- Import JSON and Export JSON stay, in the card Config JSON

### 2026-12-24: New order of the Events cards on wide pages

UI design 1798098052-db19.

- From a content width of 704px, Installs and Uninstalls are stacked on the left. Store closed, Store reopened, Real uninstalls and Old uninstalls are a 2 by 2 block on the right

### 2026-12-24: Reviews, compact cards, 4 tabs in Settings

Events Analytics rev 285, Reviews Analytics rev 66, UI design 1798055927-124a.

- Page Reviews: rating, chart of new reviews by app, 5★, 3–4★ and 1–2★ groups with competitors, and bad reviews for the Settings password
- Daily crawl of the App Store for each app and its competitors, with Refresh data and live progress
- Bad review reasons in the config and the seed, guessed by regex or picked by hand in Settings. An app that already exists has none until they are added in Settings
- Number cards show their change next to the number, green for good and red for bad. New card Total paid, and a rate for Old uninstalls
- New main color, lighter text, 12px of padding in cards. Pickers fill the line when they are alone on it
- The two keys moved from their own tab to Basic Info
- Data warnings are only sent to the Settings password
- A refresh that has to wait says until when, also after a scheduled sync
- `GET /api/settings/app-store/{handle}` answers 404 for an unknown handle, and calls the number of reviews `total`

### 2026-12-23: Tuned UI, settings for reviews

Events Analytics rev 245, section 5.5 of Reviews Analytics rev 46, UI design 1798029516-147a.

- The layout depends on the width of the content, not of the window. Controls are 32px high and cards have 16px of padding
- One preset list for all calendars, and Last 30 days as the default. The calendar has two months, or is a sheet with one month on narrow screens
- Data warnings are closed at first and show their count. In a Settings session they link to the place to fix
- A Report session shows no links to Settings
- Settings tabs Basic Info, Pricing, Reviews & Competitors, Keys and Danger zone. The first three share one draft and save one version
- App Store handles can be pasted as links and are looked up on the App Store
- Dialogs and sheets are placed above the whole page

### 2026-12-23: Refresh data, page margins, review handles in the config

Parts of Events Analytics rev 245, Reviews Analytics rev 46 and UI design 1798025942-c9da.

- Refresh data button on App events, with live progress there and in the sidebar
- `POST /api/refresh` and `GET /api/progress`
- An error of a sync is shown next to the button, with Retry, instead of in a separate note
- Page margins of 16px below 704px and 32px from there
- Config group `reviews` with the App Store handle and competitors, also in the seed

### 2026-12-23: First version

Technical design rev 229, UI design 1798013189-c4f3.

- Rust server: sync, counting, report API and settings API (`f2f6e30`)
- A canceled subscription is final (`06dfbb8`)
- Svelte page: report and settings (`85cba23`)
- README (`3e46127`)
- Passwords need 6 characters or more (`404846f`)
- Typed keys can be shown, and a failed key test shows the raw API answer (`985f235`)
- Charts return to the report period when it changes, and wide pages are centered (`3200dd8`)

## UI design files

First 12 characters of the `sha256` of each file in `project/`, for version 1798098052-db19.

```text
cfdc41ca0a47  ChartEvents.dc.html
44ed97ce317a  ChartMerchants.dc.html
dd906cd08214  ChartOnetime.dc.html
f571439f347c  ChartSubs.dc.html
e33d05df1495  Earnings.dc.html
ac224608d613  LoginPhone.dc.html
bb02a282283a  LoginReport.dc.html
0f66eebd4ab1  LoginSettings.dc.html
a353dbe08166  LoginSetup.dc.html
37698b4a4b15  LoginStates.dc.html
88fe60d2cf39  Main.dc.html
a94d8de013a1  MainPhone.dc.html
49b318fb1732  MainPhoneMenu.dc.html
a75f118ccaef  MainPickerDesktop.dc.html
857a3f737d18  MainPickerPhone.dc.html
27b5236845cc  MainPickerTablet.dc.html
f8f7529e7e81  MainReportSession.dc.html
f85c5be5a892  MainTablet.dc.html
a4096c2242da  MainTabletMenu.dc.html
28964466ea82  MainWarningsOpen.dc.html
96750f152d52  MainWide.dc.html
7370c3ea0575  PopAppPicker.dc.html
f4971a0d9d41  PopDateChart.dc.html
67c803972a9d  PopDateReport.dc.html
549a2c05c065  PopDateSheet.dc.html
08213df20ae9  PopGroupBy.dc.html
0c05b0b8f479  PopGroupBySheet.dc.html
988e32ed76bb  RefreshStates.dc.html
e253ec7038f4  ReportStates.dc.html
cd88a50ddb66  Reviews.dc.html
e6444f33c9ff  ReviewsEmpty.dc.html
bac2cf946e54  ReviewsPhone.dc.html
2c76ff0a354b  ReviewsReport.dc.html
e7dfa4656f0f  ReviewsStates.dc.html
af0f905b2fa1  ReviewsTablet.dc.html
4b41a1c80570  SetAddApp.dc.html
87868381c53a  SetAppConfig.dc.html
8dfb15206b24  SetAppDanger.dc.html
bbc89ef97ed5  SetAppPricing.dc.html
0a1b5ef3be8a  SetAppReviews.dc.html
2735cfbf78c2  SetApps.dc.html
a6e2ad845a83  SetDeleteDialog.dc.html
c6c932190f50  SetGeneral.dc.html
f57b3525cd1d  Sidebar.dc.html
7fe205b5c57b  Traffic.dc.html
f3ff58eb085f  canvas.json
```
