# Stage 10: information and extras on macOS Implementation Plan

**Goal:** the original's quotas and alerts, footprints (Recap), session history, multiple pets, Codex Pets and the official theme catalog, starting with what works with Claude Code alone.

**Architecture:** a new crate, `crates/extras`, holds the rules and the files of these features, with no UI and no network of its own: every module takes its folder, its clock and its fetcher from the caller, so tests run in temporary folders with recorded fixtures. `core` stays free of files. The Settings window gets two files, `crates/ui/src/quota.rs` (the Sessions quota rows) and `crates/ui/src/recap.rs` (the Recap tab). `apps/desktop` gets one module, `extras.rs`, and a few lines in `app.rs`.

**Tech Stack:** Rust 2024, serde_json 1.0.157, sha2 0.11 and hmac 0.13 (Recap keys and theme hashes), png 0.18 and image 0.25 (Codex Pet sheets), `/usr/bin/curl` for the two downloads (catalog and archive; a fixed system program, never a downloaded one).

**Spec:** [QUOTA, RECAP, HIST, COMP, CPET and OTHEME in the parity matrix](../05-parity.md), upstream at `e911c8b0`.

## Global Constraints

- No conversation content is stored: no prompts, answers, tool input or output, and no title taken from what was typed. Recap keeps counts and keyed hashes; history keeps ids, folder, times and the session's own title.
- A value that was not measured shows as `—`, never as 0.
- Tampered packages and themes are refused (size, SHA-256, paths, links, markers). Nothing from a downloaded theme or pet is run; only pictures and `theme.json` are read.
- Tests use temporary folders, never the real `~/.claude`, `~/.codex` or `~/.clawd`.
- Other agents' quota sources (Kimi, DeepSeek and the rest) are built by the stage 7 session; here the providers are a trait with a recorded fixture.
- Build with `CARGO_TARGET_DIR=target/dev`.

## Review Focus

1. A quota window that was never reported shows `—`, and an older report never overwrites a newer one (task 1).
2. An alert is never shown twice for one window, and a failed notification is retried with backoff, not lost (task 2).
3. A Recap line with anything outside its allowlist is dropped; the files hold no ids in clear (task 4).
4. A history row whose folder vanished is never resumed (task 6).
5. A catalog entry or archive whose size or hash differs is refused and leaves nothing behind (task 9).

---

### Task 1: quota buckets, Claude's limits and the account store

**Files:** create `crates/extras/{Cargo.toml,src/lib.rs,src/quota.rs}`, `crates/extras/tests/quota.rs`, `tools/record-quota.cjs`, `crates/extras/tests/cases/quota.json`.

**Interfaces:**

```rust
pub struct Bucket { pub used_percent: u8, pub window_minutes: Option<u32>, pub reset_at: Option<i64>,
                    pub captured_at: Option<i64>, pub amount: Option<f64>, pub baseline: Option<f64>, pub currency: Option<Currency> }
pub fn normalize_bucket(value: &Value) -> Option<Bucket>;
pub fn normalize_group(value: &Value, fields: &[&str]) -> Option<BTreeMap<String, Bucket>>;
pub fn anchor_relative_reset(seconds: f64, now_ms: i64) -> Option<i64>;
pub fn claude_rate_limits(statusline: &Value) -> Option<BTreeMap<String, Bucket>>;
pub fn claude_model_label(statusline: &Value) -> Option<String>;
pub trait Provider { fn key(&self) -> &str; fn fetch(&mut self, now_ms: i64) -> Result<Group, String>; }
pub struct AccountStore; // per source, newest-wins, prune of expired windows, persisted with 0600
```

- [x] **Step 1:** record the original (`hooks/quota-bucket.js`, `hooks/claude-rate-limits.js`, `src/quota-balance.js`, `src/state-account-quota.js`) on hand-written payloads: buckets, groups, statusline payloads, model labels, store updates out of order.
- [x] **Step 2:** tests replay every case; a provider fixture feeds the store.
- [x] **Step 3:** implement. Run `cargo test -p extras --test quota`.

### Task 2: quota alerts

**Files:** `crates/extras/src/alerts.rs`, `crates/extras/tests/alerts.rs`, `tools/record-quota.cjs` (alerts part).

Port `src/quota-alerts.js`: thresholds (default 20 and 10), one notice per threshold per window, a jump straight to the lowest takes the higher ones too, recovery after a low window ends, no notice for cached or stale buckets or before the app started, a history file of hashed keys (0600, 256 records, 60 days), and failed notices retried at 30 s doubling to 15 min.

- [x] **Step 1:** record scripted stories of observations against the original with a fake clock and a fake notifier.
- [x] **Step 2:** replay them; tests for the history file (bad lines, too big, foreign keys).
- [x] **Step 3:** implement.

### Task 3: the quota ring's geometry and labels

**Files:** `crates/extras/src/ring.rs`, `crates/extras/tests/ring.rs`.

Port `src/quota-ring-geometry.js`: which windows a ring shows, used or remaining, the arc lengths and colours by level, and the reset label; `—` for a window with no number.

- [x] **Step 1:** record the geometry for a grid of percentages, modes and providers.
- [x] **Step 2:** replay; implement.

### Task 4: Recap events, metrics, time and journal

**Files:** `crates/extras/src/recap/{mod,event,metrics,time,journal,aggregate}.rs`, `crates/extras/tests/recap.rs`, `tools/record-recap.cjs`.

Port `src/recap-event.js`, `recap-metrics.js`, `recap-time.js`, `recap-store.js`, `recap-journal.js` and `recap-aggregate.js`: the allowlisted event, which hooks count as a started session, a completed turn and a tool call (Claude Code here; the other agents' policies are kept as data), local date and hour by time zone, the keyed hashes (HMAC-SHA-256 with a salt made on first use), the journal of 14 days and the daily summaries of 400 days.

- [x] **Step 1:** record the metric mapping, local times (UTC, São Paulo, a DST zone), and an aggregate over recorded journal lines.
- [x] **Step 2:** replay; tests that a record with extra fields or a clear id is refused, and that files are 0600 in 0700 folders.
- [x] **Step 3:** implement. Time zones come from the caller (`localtime_r` in the app).

### Task 5: Recap tab and recording

**Files:** `crates/ui/src/recap.rs`, `crates/ui/src/lib.rs` (one line in `TABS`, keys out of `not_shown()`), `apps/desktop/src/extras.rs`, `apps/desktop/src/app.rs` (one call where events arrive).

- [x] **Step 1:** test in `crates/ui/tests/screens.rs` that the Recap tab exists, has `recapEnabled` and its clear button, and that its words exist in both languages.
- [x] **Step 2:** the app records each event when `recapEnabled` is on, in `~/.clawd-native/recap/`.
- [x] **Step 3:** the summary (today, this week, this month, this year, as the original) is described by `extras::recap::summary` and shown with `—` for what the agent cannot measure. The rules and the `—` are done and tested; they are drawn on the Footprints tab since stage 5.

### Task 6: session history and resume

**Files:** `crates/extras/src/history.rs`, `crates/extras/tests/history.rs`, `tools/record-history.cjs`, `hooks/clawd-native-hook.js` (sends `cwd`), `crates/server/src/report.rs` and `crates/core/src/event.rs` (carry it).

Port `hooks/session-history.js`, `src/session-history-loader.js` and the resume command of `src/launch-claude.js`: one file per session under `session-history-v1/`, 200 files and 30 days at most, debounced for 30 s, interrupted sessions (a reboot since) first, and resume only into a folder that still exists, with `claude --resume <id>` in Terminal.

- [x] **Step 1:** record write and load stories against the original in a temporary home.
- [x] **Step 2:** replay; tests that titles taken from prompts are never stored and that a link or foreign file is not overwritten.
- [x] **Step 3:** implement; the app writes from arriving events.

### Task 7: multiple pets

**Files:** `crates/extras/src/companions.rs`, `crates/extras/tests/companions.rs`, `tools/record-companions.cjs`.

Port `src/companion-pets-store.js`, `src/companion-pet-state.js` and `src/companion-pet-hit.js`: the catalog file with its backup, the operations, assignments of agents to pets, the state each pet shows, and the hit margins.

- [x] **Step 1:** record store operations and state projections.
- [x] **Step 2:** replay; implement.
- [x] **Step 3:** the extra pet windows in the app (`apps/desktop/src/app/companions.rs`, 2026-12-22) and their Settings tab: add, name, show, theme, size, delete, and which pet shows each tool. The main pet no longer reacts to a tool that a visible extra pet shows (`Machine::set_elsewhere`); its session stays in the HUD and the Dashboard.

### Task 8: Codex Pets

**Files:** `crates/extras/src/codex_pet.rs`, `crates/extras/tests/codex_pet.rs`, `tools/record-codex-pet.cjs`.

Port `src/codex-pet-importer.js` and `src/codex-pet-adapter.js`: the `clawd://import-pet` link and its https and host rules, the zip checks, the package (`pet.json` and its sprite sheet, version 1 or 2 atlas), and a theme made of it. The original wraps the sheet in SVG with CSS steps; here each row becomes an animated PNG, which the theme engine already plays.

- [x] **Step 1:** record URL verdicts and package verdicts on hand-made packages.
- [x] **Step 2:** replay; a made-up sheet becomes a theme that `theme::cache::read` accepts.
- [x] **Step 3:** implement; `sync` turns every package of `~/.codex/pets` into a theme at start, removing the ones whose package is gone.

### Task 9: official theme catalog

**Files:** `crates/extras/src/catalog.rs`, `crates/extras/src/catalog_snapshot.json` (the original's catalog, data only), `crates/extras/tests/catalog.rs`, `tools/record-catalog.cjs`.

Port `src/official-theme-catalog.js`, `official-theme-download.js` and `official-theme-installer.js`: the catalog's rules (hosts, sizes, hashes, versions), the cached copy and the built-in snapshot, the state of each theme (not installed, installed, update, needs a newer app), the download with size and SHA-256 checks into a part file, and the install through the zip importer with the official marker.

- [x] **Step 1:** record catalog verdicts on the snapshot and on broken copies.
- [x] **Step 2:** replay; a local archive with a wrong hash, a wrong size, a link or a `..` path is refused and leaves nothing.
- [x] **Step 3:** implement; the fetcher is a trait. The `curl` fetcher and the theme list that calls it wait for the Theme tab: see *Gaps*. The catalog's themes are named `hash-sage` and `whale-chan`, which the zip importer reserves, so the install ports the original installer's own extraction (one `<id>/` folder, plain files and folders by their Unix mode, no links, size limits) instead of going through `theme::import_zip`.

### Task 10: Sessions quota rows and the app

**Files:** `crates/ui/src/quota.rs`, `crates/ui/src/tabs.rs` (call it from Sessions, keys out of `not_shown()`), `apps/desktop/src/extras.rs`, `hooks/clawd-native-statusline.js`, `crates/server/src/*` (the `claude_quota` field).

- [x] **Step 1:** test that the Sessions tab shows the quota rows and that no quota key is left without a control or a reason.
- [x] **Step 2:** the server accepts `claude_quota` from local statusline posts when `claudeQuotaCollectionEnabled` is on; the store and the alerts run in the app; alerts use the notification the app already has.
- [x] **Step 3:** installing the statusline command in `settings.json` (2026-12-21, see below).

### Task 11: acceptance

- [x] Workspace tests, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] Measurements below.

## Upstream tests

Ported as recordings or as Rust tests: `quota-bucket`, `claude-rate-limits`, `quota-alerts`, `quota-alerts-backoff`, `quota-ring-geometry`, `quota-palette`, `state-account-quota`, `recap-event`, `recap-metrics`, `recap-time`, `recap-journal`, `recap-aggregate`, `recap-store`, `recap-settings-contract`, `session-history`, `session-history-loader`, `launch-claude` (resume arguments), `companion-pets`, `companion-pet-hit`, `codex-pet-importer`, `codex-pet-adapter`, `official-theme-catalog`, `official-theme-download`, `official-theme-installer`, `official-theme-snapshot`.

Not applicable: Electron IPC and preload tests (`quota-notification-ipc`, `recap-private-permissions-electron`, `main-*`, `*-renderer`, `*-ui-runtime`, `settings-recap*-render`), and the Kimi and DeepSeek tests (stage 7).

## Results

Branch `stage-10`, not merged into `main`.

### What was built

- `crates/extras`: `quota` (buckets, Claude's limits, the account store and the `Provider` trait), `alerts`, `ring`, `recap` and `recap_time`, `history`, `companions`, `codex_pet` and `catalog`, each replayed against recordings of the original made by `tools/record-{quota,recap,history,companions,codex-pet,catalog}.cjs`. 34 tests, and one ignored that measures.
- `crates/ui`: the quota ring and reminders section of Sessions (`quota.rs`) and the Footprints tab (`recap.rs`), after Shortcuts as in the original. `recapEnabled`, `sessionHudShowQuota`, `quotaRingDisplayMode`, `quotaMergeSources`, `quotaAlertsEnabled`, `quotaAlertThresholds`, `quotaRecoveryAlertsEnabled` and `claudeQuotaCollectionEnabled` left `not_shown()`. The words come from the original through `tools/record-ui-strings.cjs`, which now takes keys with underscores.
- `crates/theme`: `zip_files` and `zip_read` expose its checked zip reader, with each entry's Unix mode and name as written, for pet zips and official archives.
- The hook sends the session's folder (`cwd`) for the history's resume command; the server and `core::Event` carry it. The hook test that said no path is sent now checks that only the folder is.
- `hooks/clawd-native-statusline.js`: a Claude Code status line that sends only the session id and the 5-hour and 7-day limits, as `metadata_only` (no session starts or changes), and prints model, context and weekly use.
- `apps/desktop/src/extras.rs` and twelve lines in `app.rs`: Footprints and the session history are recorded on the server threads, Claude's quota goes to the store and the reminders when `claudeQuotaCollectionEnabled` is on, and `~/.codex/pets` is made into themes at start on a thread of its own. Reminders are shown through `osascript display notification` until the app is a bundle that can ask for its own notifications.

### Deviations from the original

- Codex Pets: each atlas row is an animated PNG (`codex-pet-*.png`) instead of an SVG wrapper with CSS steps; the directional drag picture is two pictures, `codex-pet-drag-left-loop.png` and `codex-pet-drag-right-loop.png`. The marker is `managedBy: "clawd-native"`, so the original's themes and ours never claim each other's folders. A bracketed private IPv6 host in an import link (`https://[::1]/…`) is refused when the link is read; the original refuses it only when it looks the name up. Non-ASCII hosts are refused (no IDNA). The original's legacy `profiles.json` import for companions and Codex's process dedupe are not ported.
- Catalog: the original throws away its saved copy every time when a theme has no `showcase` or `preview`, because it checks the normalized `null`s as new entries; here the `null`s count as missing and the copy is kept.
- Footprints in the app: the original asks the session list whether a `Stop` finished a turn; here a `Stop` that no stop hook held back and that is not a subagent's counts as one. The daily sums are saved at the end of each turn or after 30 seconds, not on every event (see the measurements); the journal line of every event is written at once.

### Measurements

Release build, this Mac, `HOME` in a temporary folder, `tools/measure.sh <pid> 15`.

| What | Result |
|---|---|
| App idle with the stage 10 module (Footprints on) | 12 MB, 0.67% of one core |
| 300 hook events posted in 3 s, then idle | 0.17 s of CPU in all (about 0.6 ms an event, state machine and HUD included); 14 MB, 0.60% idle after |
| Footprints journal line and history file, per event (`cargo test --release -p extras --test recap -- --ignored --nocapture`) | 0.18 ms and 0.10 ms |
| Saving the daily sums (`fsync`) | 3.8 ms each: hence saved once a turn or every 30 s |
| Footprints journal | about 476 bytes an event (300 events: 145 KB); kept 14 days |
| Two Codex Pets made into themes and read back twice (`codex_pet` sync test, release) | 0.34 s |

Nothing was measured with several pets at once: the extra pet windows are not built (see *Gaps*).

### The quota ring on screen (2026-12-21)

Beside the pet, with the HUD: a click on the pet opens both and the pin keeps both. Up to three coins, each with one or two rings and a number; a click opens the Dashboard. *Show the ring*, *used or remaining* and *merge machines* take effect. Turning Claude's quota off erases what was collected, as in the original.

Different from the original: a letter instead of the provider's logo. Since 2026-12-22 a ring above 85% breathes (not with *Reduce motion*), by an animation the system runs, and the number goes back to the usual window for 1.6 s when that one moves while another has its place.

Checked in the app with a temporary home and made-up limits: the window opened beside the pet, 15 MB asleep. Not looked at beside a real pet with the HUD open.

### Claude Code's status line (2026-12-21)

*Read local Claude quota* now puts the status line in `~/.claude/settings.json` when it is turned on, and takes it out when turned off. If there is another status line, the owner is asked first; it is kept in `~/.clawd-native/hooks/claude-statusline-before.json`, goes on being the one shown (stopped after 3 seconds if stuck), and comes back when the switch is turned off. Tested with temporary folders only, never with a real Claude Code.

### Gaps

- **Multiple pets, what differs from the original.** The place of each pet is kept in its own `~/.clawd-native/companion-<id>.json`, as the main pet's, and not in the catalog. An extra pet has no click reactions, gravity, mini mode or eyes that follow the cursor; the original has none either. At most six can be added here. Sounds play for extra pets with the main pet's theme sounds. A new pet starts with the main pet's theme, since the original's `clawd` theme is not in this app; a pet whose theme cannot be opened keeps the drawing it had.
- **Multiple pets, not tested.** Dragging, the right-click menu, the delete question and VoiceOver by hand; a second display; an extra pet with a theme converted from outside. Creating, dressing, resizing, assigning, hiding and deleting were driven by temporary test code through the same functions the page calls, with events sent by `curl`. Cost, release build on the M1: 12 MB with no extra pet, 13 with one, 14 with two (15 while both work); our CPU at most 0.1% of a core. WindowServer, with everything else open, read 28, 29 and 31% at rest and 31 and 34% with one and two working: single 10 s readings, so only a hint.
- **Codex's limits** are read from its session log since 2026-12-22 (`codexQuota` and `codexSparkQuota`, recorded cases in `quota.json`); not seen with a real account. Kimi and DeepSeek came the same day, below.
- **Settings changes while running** take effect at once since stage 5.

### Kimi, DeepSeek, the catalog, pet links and the grid (2026-12-22)

- **Kimi Code's quota** and **DeepSeek's balance** have their rows on Sessions (in the original they are on each tool's card): a switch, the key, how it is, and *Refresh* or *Reconnect*. The keys are in the Keychain (`kimi-code-api-key`, `deepseek-api-key`) and go only to the provider's own address in a header; redirects are not followed. Kimi is asked only on a click, and a new key takes the place of the old one only once accepted; DeepSeek is asked every 5 minutes while its switch and tool are on, until a refusal. `~/.clawd-native/deepseek-balance.json` keeps the amount the next one is compared with, and no key. How the answers are read is recorded from the original by `tools/record-accounts.cjs`.
- **What shows beside the pet**: with more than one provider, a switch for each on Sessions, three at most.
- **Official themes** on the Theme tab: the list, download, cancel and uninstall, through the system's `curl`. The list is asked from GitHub once when the tab opens; a theme only on a click. `hash-sage` is not offered: its licence allows it only in Clawd on Desk. The preview pictures and the *View animations* link are not shown.
- **Codex Pets by link and by zip**: `clawd://import-pet` works from the app bundle, after a question; the Theme tab also takes a zip and updates the pets. Deleting such a theme puts the pet's package in the Trash too.
- **The Footprints grid**: hours or days of the period, and the choice of one tool in place of the original's highlight. How much of each hour was recorded is not tracked: a square with nothing says that nothing was recorded.

### For the owner to check

- With the status line added by hand (`"statusLine": {"type": "command", "command": "node <repo>/hooks/clawd-native-statusline.js"}`) and *Read local Claude quota* on, that `~/.clawd-native/quota-accounts.json` fills, and that a reminder appears when the 5-hour or weekly limit drops below the chosen level (macOS may ask to allow notifications from Script Editor).
- That `~/.clawd-native/recap/` and `~/.clawd-native/session-history-v1/` hold no prompt, answer or title typed by you after a day of use.
- With a real Codex Pet in `~/.codex/pets`, that its theme looks right in each state and that the drag picture turns to the side it is dragged to.

### Not tested

- Kimi's and DeepSeek's real servers, and any real key: only answers written by hand and a local stand-in. The new rows were not looked at on screen, nor the ring breathing.
- `clawd://` links opened by a browser, and the grid inside the window: it was only drawn to an image.
- Anything on the real `~/.claude`, `~/.codex` or `~/.clawd-native`: every test and the measurements used temporary folders.
- Real downloads: the catalog and archives were tested with files in place of the network; no request was made to GitHub.
- Notifications on screen: `osascript` was not run in tests, and no alert was shown during the measurements (quota collection is off by default).
- Real Codex Pet packages: only made-up sheets.
- A real Claude Code status line payload: the script was tested on a hand-written one.
