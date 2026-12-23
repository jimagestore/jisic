# Changelog

What Jisic has implemented, compared with its two design documents. Read this file before you change code, and update it in the same commit as the change.

## Implemented versions

| Document | Implemented version | Where the version is |
| --- | --- | --- |
| [Technical design](https://claude.ai/artifact/Bf8he1tDwSmp7RsvjQqd7P) | rev 229 | `rev` of the `<doc>` element |
| [UI design](https://claude.ai/artifact/4MGgLq27M56gAoppXUH2FZ) | 1798013189-c4f3 | `version` of the artifact |

Last checked against the code: 2026-12-23.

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
| 3. Settings: apps, config versions, keys, passwords, audit log | Done | `rust/src/apps.rs`, `rust/src/secrets.rs`, `rust/src/auth.rs`, `rust/src/api/settings.rs` |
| 4 and 5. Expected size and measured speed | Information only | |
| 6 and 6.1. Folders and files | Done. Some helper files are not in the document | |
| 7. Open questions | The temporary choices of the document are used, see below | |

## Status: UI design

| Screens | Status | Code in `svelte/src/lib/components/` |
| --- | --- | --- |
| App events: `Main*`, `Chart*`, `ReportStates` | Done | `ReportPage`, `StatCards`, `OneTimeCards`, `PlanTable`, `PlanChanges`, `UnitTable`, `TrendChart`, `WarningsTable` |
| Date range, group and app pickers: `MainPicker*`, `Pop*` | Done | `IntervalPicker`, `GroupPicker`, `AppPicker` |
| Sidebar and menu: `Sidebar`, `Main*Menu` | Done | `Sidebar`, `../../App.svelte` |
| Sign in and first setup: `Login*` | Done | `LoginForm` |
| Settings: `Set*` | Done | `SettingsPage`, `GeneralSettings`, `AppList`, `AppForm`, `AppPage`, `ConfigEditor`, `KeysForm`, `DangerZone` |
| Future page: `Reviews`, `Earnings`, `Traffic` | Not implemented | Shown as "Coming soon" in `Sidebar` |

## Not implemented

| Item | Document | Note |
| --- | --- | --- |
| Reviews, Earnings and Traffic pages | UI design, page "Future" | No API or data source yet |
| App Store crawler | Technical design, end of section 6 | Planned for later |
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
| Progress of the first sync | UI design shows a bar | The bar has no percentage, because the total is unknown |
| Key fields | Password fields | Also have a button that shows the typed key. Saved keys are never shown |
| Failed key test | Shows the result | Also shows the raw answer of the API |

## History

Newest first. Each entry says what changed, and which document versions it covers.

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

First 12 characters of the `sha256` of each file in `project/`, for version 1798013189-c4f3.

```text
068ee6381435  ChartEvents.dc.html
457ca92d6459  ChartMerchants.dc.html
5023f8393acb  ChartOnetime.dc.html
e03666ddcac4  ChartSubs.dc.html
2b5fc01586e8  Earnings.dc.html
fd85ce8133fb  LoginPhone.dc.html
bbe90a7800c6  LoginReport.dc.html
93b9bdfc0974  LoginSettings.dc.html
44a8062b8cfa  LoginSetup.dc.html
d6bc0593ecac  LoginStates.dc.html
a7045b8c515f  Main.dc.html
42c129e7114c  MainPhone.dc.html
155c3b5b2edb  MainPhoneMenu.dc.html
dcb05cf91a06  MainPickerDesktop.dc.html
78587d0237e3  MainPickerPhone.dc.html
14e472fed73b  MainPickerTablet.dc.html
90d413439e2b  MainTablet.dc.html
024a45b5e246  MainTabletMenu.dc.html
ab897813194e  MainWide.dc.html
40fa8c034a6e  PopAppPicker.dc.html
b9fcd4ccf043  PopDateChart.dc.html
698283f5f46f  PopDateReport.dc.html
27726667cb52  PopDateSheet.dc.html
ddf5fa580c9a  PopGroupBy.dc.html
7c63db0c7775  PopGroupBySheet.dc.html
d9f2021f323c  ReportStates.dc.html
6906dbc38079  Reviews.dc.html
28c7f5d47bb9  SetAddApp.dc.html
a0e7137387b2  SetAppConfig.dc.html
129bd2e676db  SetAppDanger.dc.html
85ced648f963  SetAppKeys.dc.html
40d16980eac8  SetApps.dc.html
ef701514b7fa  SetDeleteDialog.dc.html
0f9d7990c4ca  SetGeneral.dc.html
c249cc0b5610  Sidebar.dc.html
8f144cd9a956  Traffic.dc.html
5ca7e7f548d0  canvas.json
```
