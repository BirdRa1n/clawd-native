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

- [ ] **Step 1:** record the original (`hooks/quota-bucket.js`, `hooks/claude-rate-limits.js`, `src/quota-balance.js`, `src/state-account-quota.js`) on hand-written payloads: buckets, groups, statusline payloads, model labels, store updates out of order.
- [ ] **Step 2:** tests replay every case; a provider fixture feeds the store.
- [ ] **Step 3:** implement. Run `cargo test -p extras --test quota`.

### Task 2: quota alerts

**Files:** `crates/extras/src/alerts.rs`, `crates/extras/tests/alerts.rs`, `tools/record-quota.cjs` (alerts part).

Port `src/quota-alerts.js`: thresholds (default 20 and 10), one notice per threshold per window, a jump straight to the lowest takes the higher ones too, recovery after a low window ends, no notice for cached or stale buckets or before the app started, a history file of hashed keys (0600, 256 records, 60 days), and failed notices retried at 30 s doubling to 15 min.

- [ ] **Step 1:** record scripted stories of observations against the original with a fake clock and a fake notifier.
- [ ] **Step 2:** replay them; tests for the history file (bad lines, too big, foreign keys).
- [ ] **Step 3:** implement.

### Task 3: the quota ring's geometry and labels

**Files:** `crates/extras/src/ring.rs`, `crates/extras/tests/ring.rs`.

Port `src/quota-ring-geometry.js`: which windows a ring shows, used or remaining, the arc lengths and colours by level, and the reset label; `—` for a window with no number.

- [ ] **Step 1:** record the geometry for a grid of percentages, modes and providers.
- [ ] **Step 2:** replay; implement.

### Task 4: Recap events, metrics, time and journal

**Files:** `crates/extras/src/recap/{mod,event,metrics,time,journal,aggregate}.rs`, `crates/extras/tests/recap.rs`, `tools/record-recap.cjs`.

Port `src/recap-event.js`, `recap-metrics.js`, `recap-time.js`, `recap-store.js`, `recap-journal.js` and `recap-aggregate.js`: the allowlisted event, which hooks count as a started session, a completed turn and a tool call (Claude Code here; the other agents' policies are kept as data), local date and hour by time zone, the keyed hashes (HMAC-SHA-256 with a salt made on first use), the journal of 14 days and the daily summaries of 400 days.

- [ ] **Step 1:** record the metric mapping, local times (UTC, São Paulo, a DST zone), and an aggregate over recorded journal lines.
- [ ] **Step 2:** replay; tests that a record with extra fields or a clear id is refused, and that files are 0600 in 0700 folders.
- [ ] **Step 3:** implement. Time zones come from the caller (`localtime_r` in the app).

### Task 5: Recap tab and recording

**Files:** `crates/ui/src/recap.rs`, `crates/ui/src/lib.rs` (one line in `TABS`, keys out of `not_shown()`), `apps/desktop/src/extras.rs`, `apps/desktop/src/app.rs` (one call where events arrive).

- [ ] **Step 1:** test in `crates/ui/tests/screens.rs` that the Recap tab exists, has `recapEnabled` and its clear button, and that its words exist in both languages.
- [ ] **Step 2:** the app records each event when `recapEnabled` is on, in `~/.clawd-native/recap/`.
- [ ] **Step 3:** the summary (today, 7 days, 30 days) is described by `extras::recap::summary` and shown with `—` for what the agent cannot measure.

### Task 6: session history and resume

**Files:** `crates/extras/src/history.rs`, `crates/extras/tests/history.rs`, `tools/record-history.cjs`, `hooks/clawd-native-hook.js` (sends `cwd`), `crates/server/src/report.rs` and `crates/core/src/event.rs` (carry it).

Port `hooks/session-history.js`, `src/session-history-loader.js` and the resume command of `src/launch-claude.js`: one file per session under `session-history-v1/`, 200 files and 30 days at most, debounced for 30 s, interrupted sessions (a reboot since) first, and resume only into a folder that still exists, with `claude --resume <id>` in Terminal.

- [ ] **Step 1:** record write and load stories against the original in a temporary home.
- [ ] **Step 2:** replay; tests that titles taken from prompts are never stored and that a link or foreign file is not overwritten.
- [ ] **Step 3:** implement; the app writes from arriving events.

### Task 7: multiple pets

**Files:** `crates/extras/src/companions.rs`, `crates/extras/tests/companions.rs`, `tools/record-companions.cjs`.

Port `src/companion-pets-store.js`, `src/companion-pet-state.js` and `src/companion-pet-hit.js`: the catalog file with its backup, the operations, assignments of agents to pets, the state each pet shows, and the hit margins.

- [ ] **Step 1:** record store operations and state projections.
- [ ] **Step 2:** replay; implement.
- [ ] **Step 3:** the extra pet windows in the app. See *Gaps*.

### Task 8: Codex Pets

**Files:** `crates/extras/src/codex_pet.rs`, `crates/extras/tests/codex_pet.rs`, `tools/record-codex-pet.cjs`.

Port `src/codex-pet-importer.js` and `src/codex-pet-adapter.js`: the `clawd://import-pet` link and its https and host rules, the zip checks, the package (`pet.json` and its sprite sheet, version 1 or 2 atlas), and a theme made of it. The original wraps the sheet in SVG with CSS steps; here each row becomes an animated PNG, which the theme engine already plays.

- [ ] **Step 1:** record URL verdicts and package verdicts on hand-made packages.
- [ ] **Step 2:** replay; a made-up sheet becomes a theme that `theme::cache::read` accepts.
- [ ] **Step 3:** implement; `sync` turns every package of `~/.codex/pets` into a theme at start, removing the ones whose package is gone.

### Task 9: official theme catalog

**Files:** `crates/extras/src/catalog.rs`, `crates/extras/src/catalog_snapshot.json` (the original's catalog, data only), `crates/extras/tests/catalog.rs`, `tools/record-catalog.cjs`.

Port `src/official-theme-catalog.js`, `official-theme-download.js` and `official-theme-installer.js`: the catalog's rules (hosts, sizes, hashes, versions), the cached copy and the built-in snapshot, the state of each theme (not installed, installed, update, needs a newer app), the download with size and SHA-256 checks into a part file, and the install through the zip importer with the official marker.

- [ ] **Step 1:** record catalog verdicts on the snapshot and on broken copies.
- [ ] **Step 2:** replay; a local archive with a wrong hash, a wrong size, a link or a `..` path is refused and leaves nothing.
- [ ] **Step 3:** implement; the fetcher is a trait, `curl` in the app.

### Task 10: Sessions quota rows and the app

**Files:** `crates/ui/src/quota.rs`, `crates/ui/src/tabs.rs` (call it from Sessions, keys out of `not_shown()`), `apps/desktop/src/extras.rs`, `hooks/clawd-native-statusline.js`, `crates/server/src/*` (the `claude_quota` field).

- [ ] **Step 1:** test that the Sessions tab shows the quota rows and that no quota key is left without a control or a reason.
- [ ] **Step 2:** the server accepts `claude_quota` from local statusline posts when `claudeQuotaCollectionEnabled` is on; the store and the alerts run in the app; alerts use the notification the app already has.
- [ ] **Step 3:** installing the statusline command in `settings.json`. See *Gaps*.

### Task 11: acceptance

- [ ] Workspace tests, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] Measurements below.

## Upstream tests

Ported as recordings or as Rust tests: `quota-bucket`, `claude-rate-limits`, `quota-alerts`, `quota-alerts-backoff`, `quota-ring-geometry`, `quota-palette`, `state-account-quota`, `recap-event`, `recap-metrics`, `recap-time`, `recap-journal`, `recap-aggregate`, `recap-store`, `recap-settings-contract`, `session-history`, `session-history-loader`, `launch-claude` (resume arguments), `companion-pets`, `companion-pet-hit`, `codex-pet-importer`, `codex-pet-adapter`, `official-theme-catalog`, `official-theme-download`, `official-theme-installer`, `official-theme-snapshot`.

Not applicable: Electron IPC and preload tests (`quota-notification-ipc`, `recap-private-permissions-electron`, `main-*`, `*-renderer`, `*-ui-runtime`, `settings-recap*-render`), and the Kimi and DeepSeek tests (stage 7).

## Results

Filled in at the end of the stage.
