# Changelog

What Jisic has implemented, compared with its two design documents. Read this file before you change code, and update it in the same commit as the change.

## Implemented versions

| Document | Implemented version | Where the version is |
| --- | --- | --- |
| [Technical design](https://claude.ai/artifact/Bf8he1tDwSmp7RsvjQqd7P), tab Events Analytics | rev 245 | `rev` of the `<doc>` element |
| Technical design, tab Reviews Analytics | None. Only 5.5, the settings, is done, from rev 46 | The same, each tab has its own |
| [UI design](https://claude.ai/artifact/4MGgLq27M56gAoppXUH2FZ) | 1798029516-147a | `version` of the artifact |

Last checked against the code: 2026-12-23.

"Implemented version" means that every change up to that version is in the code or is listed under [Not implemented](#not-implemented) or [Differences from the documents](#differences-from-the-documents).

The next part of the work is Reviews. What it needs is under [Reviews](#reviews).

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
| 3. Settings: apps, config versions, keys, passwords, audit log | Done | `rust/src/apps.rs`, `rust/src/secrets.rs`, `rust/src/auth.rs`, `rust/src/api/settings.rs` |
| `api/refresh.rs`: Refresh data and live progress (rev 245) | Done for events | `rust/src/api/refresh.rs`, `rust/src/jobs/mod.rs`, `rust/src/state.rs` |
| Reviews Analytics 5.5: group `reviews` in the config and the seed (rev 46) | Done: checked, saved, and looked up on the App Store while typing. No crawl uses it yet | `rust/src/apps.rs`, `rust/src/sources/app_store.rs`, `rust/src/api/settings.rs`, `rust/seed/` |
| 4 and 5. Expected size and measured speed | Information only | |
| 6 and 6.1. Folders and files | Done. Some helper files are not in the document | |
| 7. Open questions | The temporary choices of the document are used, see below | |

## Status: UI design

| Screens | Status | Code in `svelte/src/lib/components/` |
| --- | --- | --- |
| App events: `Main*`, `Chart*`, `ReportStates` | Done, without the "new app" badges | `ReportPage`, `StatCards`, `OneTimeCards`, `PlanTable`, `PlanChanges`, `UnitTable`, `TrendChart`, `WarningsTable` |
| Date range, group and app pickers: `MainPicker*`, `Pop*` | Done | `IntervalPicker`, `GroupPicker`, `AppPicker`, `Popup`, `../interval.ts` |
| Refresh button and Sync block: `RefreshStates` | Done | `RefreshButton`, `Sidebar`, `../syncView.ts`, `../progress.svelte.ts` |
| Layout: sidebar and 32px margins from a window of 800px. Everything else changes at a content width of 560px and 704px | Done, Settings included | `../../app.css`, `../layout.svelte.ts` |
| Sidebar and menu: `Sidebar`, `Main*Menu` | Done | `Sidebar`, `../../App.svelte` |
| Sign in and first setup: `Login*` | Done | `LoginForm` |
| Settings: `Set*` | Done | `SettingsPage`, `GeneralSettings`, `AppList`, `AppForm`, `AppPage`, `ConfigEditor`, `UnitTable`, `ReviewsForm`, `../appStore.svelte.ts`, `KeysForm`, `DangerZone` |
| `Reviews*`, `Earnings`, `Traffic` | Not implemented | Shown as "Coming soon" in `Sidebar` |

## Not implemented

### Reviews

| Item | Document |
| --- | --- |
| App Store crawl, tables, API, page and competitors | Reviews Analytics, UI design `Reviews*` |
| Refresh with `source=reviews`, and `reviews` in the progress message | Events Analytics, `api/refresh.rs` |
| Crawl right after new handles are saved, and the text in Settings that says so | Reviews Analytics 5.5, UI design `SetAppReviews` |
| `reviews.themes` in the config. It is dropped on save | Reviews Analytics 5.5 |
| Column `shop_name` of events. It is used to match reviews with merchants | Events Analytics, `0001_init.sql` and `partner_api.rs` |
| Reviews as a main item of the sidebar. It is under "Coming soon" until the page exists | UI design `Sidebar` |

### Not planned yet

| Item | Document | Note |
| --- | --- | --- |
| "New app" badges in the empty state | UI design `ReportStates` | The progress bar is there |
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
| Message of the progress | `{events, reviews}` | `{events}` until reviews exist |
| Refresh request | Sent to the job through a channel | Stored as state `queued`, then the job is woken up. The effect is the same |
| Emails in one refresh | All | Up to 250 shops, or 50 while history loads. The rest follows in the background |
| Default period and presets | Technical design: Last month, and other presets for charts. UI design: Last 30 days, one list for all | Follows the UI design, which is newer |
| Last 90 days grouped by week | 13 columns | 14 when the range touches 14 calendar weeks |
| Period button on its own line | On the left | On the right, or the calendar goes off the screen at a content width of 560 to 670px |
| Check of App Store handles | Part of the preview | Own endpoint, `GET /api/settings/app-store/{handle}`, one request per second. When the App Store does not answer, saving still works |
| Help text of Plans | "Price 0 = free plan, not counted as a sub." | Also says "Monthly price." |
| Price column in Settings | Cuts prices such as 19.99 | A bit wider |
| Key fields | Password fields | Also have a button that shows the typed key. Saved keys are never shown |
| Failed key test | Shows the result | Also shows the raw answer of the API |

## History

Newest first. Each entry says what changed, and which document versions it covers.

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

First 12 characters of the `sha256` of each file in `project/`, for version 1798029516-147a.

```text
33186ba48f7c  ChartEvents.dc.html
c0e15cddeddf  ChartMerchants.dc.html
9a83595ceeef  ChartOnetime.dc.html
67f83016b585  ChartSubs.dc.html
02df3cb8414c  Earnings.dc.html
52452fa337eb  LoginPhone.dc.html
f92cbfef096e  LoginReport.dc.html
ced9b1e673fe  LoginSettings.dc.html
a079c3a55b1a  LoginSetup.dc.html
76d1989ff8d6  LoginStates.dc.html
0ce7916c5a77  Main.dc.html
91cdfe1e5112  MainPhone.dc.html
650a16f02ca2  MainPhoneMenu.dc.html
18cc4ca99a9b  MainPickerDesktop.dc.html
fe4e27221f14  MainPickerPhone.dc.html
45e1b4fe4642  MainPickerTablet.dc.html
207d9a341556  MainReportSession.dc.html
cc757a5db6dc  MainTablet.dc.html
ce9c52b6e8c1  MainTabletMenu.dc.html
de6070847ea3  MainWarningsOpen.dc.html
0e0471648d47  MainWide.dc.html
6d785eee295f  PopAppPicker.dc.html
4434cfd23a3f  PopDateChart.dc.html
1a69820f234d  PopDateReport.dc.html
fdde455fb085  PopDateSheet.dc.html
67588782d385  PopGroupBy.dc.html
193b67eeb902  PopGroupBySheet.dc.html
49d8af1bbc63  RefreshStates.dc.html
aef07e05a85d  ReportStates.dc.html
d7c296cb626b  Reviews.dc.html
e1a71e195287  ReviewsCompetitor.dc.html
0007f8cf2bf4  ReviewsReport.dc.html
960dea74ec3c  ReviewsStates.dc.html
40d09b6b0a1c  SetAddApp.dc.html
5264203c18cf  SetAppConfig.dc.html
6035f76fd5d4  SetAppDanger.dc.html
0e0f1e403e2c  SetAppKeys.dc.html
05a5ce4dea11  SetAppPricing.dc.html
eca3141ab2d3  SetAppReviews.dc.html
44725c9a667c  SetApps.dc.html
ab62095d5352  SetDeleteDialog.dc.html
62123442a025  SetGeneral.dc.html
bbc08d354692  Sidebar.dc.html
d852c2fdd524  Traffic.dc.html
c5e0c0e4cc21  canvas.json
```
