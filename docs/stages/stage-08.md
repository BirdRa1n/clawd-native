# Stage 8: remote channels and the phone Implementation Plan

> **For agentic workers:** work task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** started on 2026-12-21 on branch `stage-08`, from the tip of `stage-05`, in a session of its own (see the [finishing plan](../finish-plan.md)).

**Goal:** a pending permission can also be answered from Telegram or Feishu/Lark, Slack and Telegram announce finished sessions, the phone watches sessions (and, with consent, pending permissions) over the LAN, remote agents drive the pet through ntfy, and Discord shows what the pet is doing. Nothing remote ever decides on its own: a drop, a timeout, a doubt or a malformed reply leaves the request to the desktop bubble or the agent's terminal.

**Architecture:** a new crate `channels` holds everything: pure parts (redaction, message and card formats, settings rules, the phone's projection and pairing, Discord's activity) and the I/O parts (an HTTP client, the Keychain, each channel's worker thread, the phone's LAN server, the Discord socket). Each channel runs on its own thread and talks to the app through two small types: the app hands it a [`Pending`] request and later its outcome; the channel hands back a `Decision` that the app turns into a choice on the main thread, where the first one wins. `apps/desktop/src/remote.rs` owns the channels; `app.rs` gains one field and three calls (asked, resolved, report). The tabs are described in `crates/ui/src/channels.rs`.

**Spec:** TG, FEISHU, SLACK, NTFY, MOB and DISC in the [parity matrix](../05-parity.md); the guides `telegram-approval.md`, `feishu-lark-remote-approval.md`, `slack-notifications.md`, `ntfy-bridge.md` and [mobile protocol v1](../../reference/upstream-docs/mobile-protocol-v1.md); upstream `src/permission.js` (remote approval), `src/secret-redact.js`, `src/telegram-*.js`, `src/feishu-*.js`, `src/slack-*.js`, `src/discord-presence-*.js`, `src/network/mobile-*.js`, `scripts/ntfy-bridge.js`, all at commit `e911c8b0`.

## Global Constraints

- Secrets (bot tokens, webhook URLs, app secrets) live in the macOS Keychain, never in `settings.json`, other files or logs. The settings keep only the non-secret parts the original keeps there (`tgApproval`, `feishuApproval`, `slackNotify`, `discordPresence`, the phone's two switches).
- A drop, timeout, doubt or malformed reply never becomes an allow or a deny. Only an explicit tap by the configured person, on a card of the same request, decides; the first decision wins and later taps do nothing.
- Text that leaves the machine is redacted (`secret-redact.js`) and escaped for its channel; commands, search patterns and tool input never leave it.
- Tests run against local fake servers on `127.0.0.1` and in temporary folders; they never touch the real Keychain, `~/.claude` or `~/.clawd`. No real bots, accounts or tokens are created.
- Recorders run the original's code (`tools/record-channels.cjs`) where it has no npm dependencies; the rest is ported from the original's tests by hand.
- The phone is read-only (protocol v1): no message from it changes anything.

## Decisions taken under the owner's freedom

- **One crate, threads, no async runtime.** Each channel is a thread with blocking HTTP (`ureq`, TLS through rustls and the system's trust store); the phone's server and Discord's socket are threads too. Nothing runs while a channel is off.
- **Keychain instead of `.env` files.** The original keeps secrets in `telegram-approval.env`, `slack-notify.env` and `feishu-approval.env` with mode 0600; this version keeps them as generic passwords of the service `clawd-native` (account `telegram-bot-token`, `slack-webhook-url`, `slack-bot-token`, `feishu-app-secret` and `feishu-app-id`). The masks the original shows are kept.
- **Telegram's legacy Go sidecar and its migration do not exist here.** `tgMigration`, `telegramMigrationLastNotified` and `feishuApprovalMigrationLastNotified` are kept untouched; a native verification is the only way to turn Telegram on, as in the original's new setups.
- **Telegram replies on macOS copy to the clipboard**, as the original does for every non-Windows session (the Windows console path and the Codex queue are Windows and Codex work).
- **The phone's page is our own**, written for protocol v1, not a copy of the original's PWA (its icons are art). The protocol, close codes, pairing and device file are the original's.
- **Feishu's long connection** is the Lark SDK's WebSocket protocol (protobuf frames), written by hand: the SDK is not in the original's repository, so this part follows the SDK's published protocol and is marked *not checked against the real service*.

## Tasks

### Task 1: crate, redaction and safe text

`crates/channels` with `redact` (the original's `redactSecrets`, JavaScript word boundaries kept), `compact` (the original's `compactRemoteApprovalText`) and `strip_invisible`.

- [x] **Step 1:** `tools/record-channels.cjs` records `redactSecrets` over a corpus (the original's test cases plus mixed text, Unicode and edge cases) into `crates/channels/tests/recorded/redact.json`; `tests/redact.rs` replays it and the original's own assertions. Fails to build.
- [x] **Step 2:** implemented; the 4 tests pass (56 recorded texts).

### Task 2: secrets, HTTP and the remote request

`secrets` (a `Secrets` trait, the Keychain store and a memory store for tests), `http` (a small blocking client: JSON, timeouts, no redirects, a base URL a test can point at a fake server, errors that never carry a URL or a body), `remote` (the payload the original's `buildRemoteApprovalPayload` and `buildRemoteElicitationPayload` build, which requests are actionable, and the `Decision` a channel returns).

- [x] **Step 1:** tests: the payload for tools with a description, a path, a Glob pattern, a Grep pattern (never sent), a URL with credentials and a query (stripped), nothing; suggestion buttons; questions; a fake server that answers late, drops, returns 500 and redirects; masks.
- [x] **Step 2:** implemented; 15 tests pass, 120 recorded payloads (`permission.js` run with a stand-in for Electron).

### Task 3: Telegram

`telegram::format` (the original's `telegram-message-format.js`: completion HTML from a Markdown subset, escaped cards, the full-width `＠`), `telegram::settings` (normalize and validate `tgApproval`, the token's shape and mask, readiness), `telegram::api` (Bot API: `getUpdates`, `sendMessage`, `editMessageText`, `answerCallbackQuery`, with the original's error classes 400/401/403/409/429/network/timeout), `telegram::runner` (one poller; approval cards with Allow, Deny and suggestion buttons whose callback data carries a random nonce; only the configured user in the configured chat; first tap wins; cards edited to the outcome; the 60-second verification card; completion notifications; replies mapped to their session, at most 1,000 for 24 hours, copied to the clipboard; questions with option buttons and an *Other* reply).

- [x] **Step 1:** record `telegram-message-format.js` and `telegram-approval-settings.js`; port the cases of `telegram-native-client`, `telegram-native-runner`, `telegram-verification-failure`, `telegram-elicitation` and `permission-telegram-approval` against a fake Bot API. Fails to build.
- [x] **Step 2:** implemented; 22 tests pass (settings: 307 recorded cases; format: 6; runner: 14 against a fake Bot API).

Notes:
- `telegram-message-format.js` needs `markdown-it`, which is not installed beside the original, so its rules were ported from its test file, not recorded. Agent output is rendered from `clawd_core::markdown`: links stay text (the original makes credential-free `http(s)` links clickable), and `~~strike~~` stays as written.
- Completion notifications carry no assistant output: the app's snapshot does not keep it (`completionOutputMode` "full" sends the same as "off").
- Not built: session trust from Telegram (*Trust this session*), the `/status` command, and the legacy sidecar migration. A reply to a completion is copied to the clipboard, as the original does on macOS; no confirmation message is sent back.

### Task 4: Slack

`slack::format` (the original's `slack-message-format.js`: Block Kit for done, error, permission and question; fallback text without output, detail or ids), `slack::settings` (`slackNotify`, webhook pinned to `hooks.slack.com` by exact host, only `xoxb-` tokens, webhook wins), `slack::client` (two serial lanes, `Retry-After` capped at 30 s, backoff for transient errors, no retry for 401/403/404, bounded queues dropping the oldest, cancel on a destination change).

- [x] **Step 1:** record the format and settings; port `slack-notify-client` and `permission-slack-announce` cases against a fake Slack. Fails to build.
- [x] **Step 2:** implemented; 17 tests pass (36 recorded messages in English and Portuguese, the sender against a fake Slack), plus 5 recorded settings sets.

Notes: `channels::completion` holds the snapshot rules shared with Telegram (once per completion event, never headless, first look only primes). The assistant's output is never sent, so `outputMode: "full"` changes nothing here and the original's "narrowing outputMode cancels" rule has nothing to cancel. Codex profile labels in titles are not built. The original's "throwing relevance predicate" case does not apply (a Rust closure cannot throw).

### Task 5: Feishu / Lark

`feishu::cards` (approval, question, status and test cards, with `safeLarkMd` and `safePlainText`), `feishu::settings` (`feishuApproval`: platform, id type, approver binding to the app id, timeouts), `feishu::api` (tenant token, send and patch an interactive card, look up an open id by email), `feishu::ws` (the long connection: endpoint, protobuf frames, ping, `card.action.trigger` events, the answer frame), and the approval flow (only the bound approver, first action wins, card patched to the outcome).

- [x] **Step 1:** record the card builders and settings; port `feishu-approval-client` and `feishu-approval-recipient` cases against a fake Feishu (HTTP and WebSocket). Fails to build.
- [x] **Step 2:** implemented; 13 tests pass (settings: 1 000+ recorded cases with readiness and the approver field; 760 recorded cards and 19 recorded taps; the runner against a fake open platform and a fake long connection: approver-only taps, every data frame acknowledged, questions step by step, a dropped connection reconnects and decides nothing, a stale token is renewed once, test card, email lookup).

Notes: the long connection (`feishu::ws`: protobuf frames, pings, acknowledgements, split events) is written from the platform's description of the official SDKs and is **not checked against the real service**; that is an owner's check. Not built: session trust from Feishu, replaying a closed card when an old one is tapped, encrypted event payloads (only needed for webhook mode, which is not used), the migration nudge. The App ID, the App Secret and the platform they belong to live in the Keychain (`feishu-credential-platform`).

### Task 6: ntfy bridge

`clawd-ntfy-bridge`, a small program of the crate: the original's `scripts/ntfy-bridge.js` (arguments and environment, the `clawd-*` tags, the server URL rules, live start then resume from the last id, replay suppression of 1,024 ids, 90-second idle reconnect with backoff up to 30 s, posting to this app's `/state` from `runtime.json`, the token never logged).

- [x] **Step 1:** port `ntfy-bridge.test.js` against a fake ntfy and a fake `/state`. Fails to build.
- [x] **Step 2:** implemented (`channels::ntfy` and the `clawd-ntfy-bridge` binary); 7 tests pass against a fake ntfy on loopback (chunked and plain bodies) and a temporary home folder.

Notes: the bridge reads `~/.clawd-native/runtime.json` (app `clawd-native`). Today's `/state` route only acts on `claude-code`, so a custom agent's states reach the app and are ignored until custom agents exist; that is outside this stage. The subscription is a small HTTP/1.1 client over the system TLS, so a silent link is caught by the socket's own read timeout.

### Task 7: the phone

`mobile::store` (the device file `mobile-devices.json` in this app's folder, mode 0600, hashed tokens, a staged next token, pairing codes in Crockford base32, twenty devices, rotation after 24 hours, a corrupt file set aside), `mobile::projection` (session and permission records exactly as v1), `mobile::server` (HTTP for `/mobile/*` and `/api/connection-info`, WebSocket `/ws` with tokens, pairing sockets, the close codes, ten clients, sixty messages a minute, twenty failed pairings per IP in ten minutes), the page (`crates/channels/pwa/`), and the pairing QR code.

- [x] **Step 1:** port `mobile-device-tokens`, `mobile-preview-server`, `mobile-pair-qr`, `permission-mobile-observation` and `settings-mobile-reset` cases with a WebSocket client in the test. Fails to build.
- [x] **Step 2:** implemented as `channels::phone` (`store`, `server`, `qr`, and the page in `src/phone/pwa/`); 15 tests pass plus one in the page module: claims, retries of a bound code across expiry and restart, promotion, hashes only on disk, mode 0600 and no temporary files left, a damaged file kept aside, a failed write changing nothing, rotation staged before it is offered, twenty devices, the QR's shape and colors; the server's files, 404s and redirect, refused tokens and pairings (4004, 1008), twenty failed pairings per address then 4003, snapshots before changes, consent closing with 4001, the six permission fields, a phone's `permission_response` ignored, 4002 on first use of a new token, revoke and reset closing with 1008, sixty messages a minute, frames over 4 KiB. The page was also paired and reloaded in a real browser against `cargo run -p channels --example phone`.

Notes: the page is written for this app, not copied. There is no old shared token (`mobile-token.json`): this app never had one, so the legacy path, its migration and the `legacy-revoked` code are left out. The projection takes ready records (`Preview`, `Shown`) from the app, which builds them in Task 9. The service worker and lock-screen notifications are left out: the LAN page is plain `http`, where browsers do not offer them (the protocol says the same). The QR code uses the `qrcodegen` crate (MIT, no dependencies). `lastSeenAt` is kept in memory and written with the next change, without the original's ten-minute flush. Store write failures are not logged.

### Task 8: Discord Rich Presence

`discord::activity` (the original's presence from the sessions: state priority, agent, project only with consent, timestamps, mirror of the pet's state), `discord::settings` (`discordPresence`), `discord::ipc` (the IPC socket `discord-ipc-0..9` in `$TMPDIR`, handshake, `SET_ACTIVITY`, reconnect with backoff, clear on quit).

- [x] **Step 1:** record the settings and activity rules; port `discord-presence-rpc` cases against a fake socket. Fails to build.
- [x] **Step 2:** implemented as `channels::discord`; 9 tests pass: 207 recorded settings cases, application ids and readiness; 136 recorded activities (agent, coarse state, folder name only with consent, 128-character cut, custom agents hidden, the mirrored image state) and the busiest-session rule; frames across split reads; against a fake Discord socket: the second candidate socket found, the handshake, the first activity, two quick changes sent once after the interval with the same start time, no repeat of an unchanged activity, ping answered, quitting clears the presence, a dropped link replays the same presence, no READY means dialing again, a new application id reconnects, no Discord keeps retrying.

Notes: images differ by design. The original points at pictures in its own GitHub repository and ships its own Discord application id; this app copies neither, so there is no built-in application (presence stays off until the owner enters an application id) and the images are asset keys (`clawd`, and with the mirror `clawd-<state>`) to upload to that application. The mirror follows the pet's state name rather than the original's sprite file names.

### Task 9: tabs and the app

`crates/ui/src/channels.rs`: Telegram, Feishu, Slack (the *IM channels* of Permissions), the phone and Discord; their keys move out of `not_shown()`; one line each in `TABS`. `apps/desktop/src/remote.rs`: starts and stops channels as the settings change, sends each asked permission to the channels and each outcome back, turns the first remote decision into the bubble's choice, sends completions and session changes to Slack, Telegram, the phone and Discord, and saves secrets entered in Settings to the Keychain.

- [ ] **Step 1:** tests in `ui` (keys, words, round trips) and for the app's decision rules in `channels::hub`. Fails to build.
- [ ] **Step 2:** implement; tests pass; the app runs with every channel pointed at local fake servers.

### Task 10: accept

Every test of the workspace, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`; resource use with the app running (channels off, and on against fake servers); notes on gaps and the owner's checks below; commit and push `stage-08`.

## Owner's checks

To do with the owner's own accounts, which this session could not create:

- (filled in as tasks finish)

## Notes and gaps

- (filled in as tasks finish)
