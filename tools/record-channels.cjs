// Records the original's remote-channel rules for crates/channels/tests.
// Usage: node tools/record-channels.cjs ../clawd-on-desk
// Only modules without npm dependencies are run; the rest is ported from the original's tests.
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === "electron") return { BrowserWindow: function () {}, screen: {}, app: { getPath: () => "/nonexistent" }, ipcMain: { on() {}, handle() {} }, globalShortcut: {}, Notification: function () {}, shell: {}, nativeTheme: {} };
  return load.call(this, request, ...rest);
};
const src = (name) => path.join(upstream, "src", name);
const out = path.join(__dirname, "../crates/channels/tests/recorded");
fs.mkdirSync(out, { recursive: true });
const write = (name, value) => {
  const file = path.join(out, name);
  const body = Array.isArray(value)
    ? `[\n${value.map((entry) => `  ${JSON.stringify(entry)}`).join(",\n")}\n]\n`
    : `${JSON.stringify(value, null, 1)}\n`;
  fs.writeFileSync(file, body);
  JSON.parse(fs.readFileSync(file, "utf8"));
  return Array.isArray(value) ? value.length : Object.keys(value).length;
};

// --- redaction -----------------------------------------------------------------------------
const { redactSecrets } = require(src("secret-redact.js"));
const REDACT = [
  "rotate sk-abcdefghijklmnop1234 now",
  "bot 123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef",
  "chat 1234567890",
  "gh github_pat_11ABCDEFG0abcdefghijklmn",
  "key AIzaSyABCDEFGHIJKLMNOPQRSTUVWX1234567",
  "aws AKIAIOSFODNN7EXAMPLE",
  "ANTHROPIC_API_KEY=supersecretvalue1234",
  "AWS_SECRET_ACCESS_KEY=supersecretvalue1234",
  "OPENAI_API_KEY=supersecretvalue1234",
  "GITHUB_TOKEN=supersecretvalue1234",
  "ANTHROPIC_API_KEY='shh-value1234'",
  '"api_key": "supersecretvalue1234"',
  "password: hunter2secretpass",
  "client_secret=supersecretvalue1234",
  "Authorization: Basic dXNlcjpwYXNzd29yZA==",
  "Authorization: Bearer abcdef1234567890token",
  'Authorization: Digest username="Mufasa", realm="r", response="RESPSECRET1234"',
  '{"api_key":"abc\\"TAILSECRET1234"}',
  "Use basic authentication for the API",
  "The bearer carries documents",
  "favorite_cookie=chocolate-chip",
  "my_token=some-config-value",
  "width=120",
  "timeout=30 retries=3",
  "mode=intercept",
  "Token Ring network",
  "Run the test suite in ./src",
  "deploy with https://hooks.slack.com/services/T00000000/B00000000/EXAMPLEexampleEXAMPLEexam now",
  "https://hooks.slack.com/workflows/T00000000/A00000000/1234567890/abcdefghijklmnop",
  "use https://hooks.slack.com/custom/opaque/credential/value now",
  "use https://hooks.slack.com:8443/edge/T00000000/super-secret?token=also-secret now",
  "use http://hooks.slack.com/services/T00000000/B00000000/plaintext-bearer now",
  "use HTTPS://HOOKS.SLACK.COM/future/path/credential now",
  "open hooks.slack.com and create a webhook",
  "",
  "42",
  "Proxy-Authorization: Basic abc\nnext line stays",
  "authorization=abc def\r\nsecond",
  "xoxb-1234567890-abcdefghij and xoxp-123-abc",
  "glpat-abcdefghijklmnop1234 ghp_abcdefghijklmnopqrstuvwx gho_ABCDEFGHIJKLMNOPQRST12",
  "sk-proj-abcdefghijkl sk-ant-api03-abcdefghijklmnop sk-short",
  "telegram:-1001234567890:12:3 and -1234567 and 123456 and 12345678",
  "token = 'it''s' secret: \"a\\\"b\" cookie:abc;next",
  "MY_APP_CREDENTIAL=abc MY_APP_CREDENTIALS: \"x y\" LOWER_token=1",
  "api-key=abc api_key=def apikey=ghi ACCESS-KEY=jkl refresh_token=mno",
  "passwd=ä😀ü password=\"ünïcode\"",
  "naïve 1234567é token=été",
  "é123456789 x1234567 _1234567 1234567_",
  "Ünicode sk-abcdefghijklmnopé next",
  "{\"token\":\"abc\",\"other\":1}",
  "TOKEN=abc;SECRET=def,PASSWORD=ghi}",
  "2026-12-21T10:00:00Z 1734777600000 12:34:56",
  "12345678:abcdefghijklmnopqrstuvwxyz_-ABC",
  "AKIA1234567890AB AKIAshort",
  "x".repeat(10) + "sk-abcdefghijklmnop",
];
const redact = REDACT.map((text) => [text, redactSecrets(text)]);
redact.push([null, redactSecrets(null)]);

console.log("redact", write("redact.json", redact));
// --- words (i18n.js), English and Portuguese -----------------------------------------------
{
  const { i18n } = require(src("i18n.js"));
  const wanted = (key) => /^(approval|tg|telegram|feishu|lark|slack|mobile|discord|ntfy|elicitation|remote|directSend)/i.test(key);
  const words = {};
  for (const lang of ["en", "pt-BR"]) {
    words[lang] = Object.fromEntries(Object.entries(i18n[lang]).filter(([key, value]) => wanted(key) && typeof value === "string"));
  }
  const file = path.join(__dirname, "../crates/channels/src/strings.json");
  fs.writeFileSync(file, `${JSON.stringify(words, null, 1)}\n`);
  console.log("words", Object.keys(words.en).length, Object.keys(words["pt-BR"]).length);
}

// --- channel settings ----------------------------------------------------------------------
const PROBES = [undefined, null, true, false, 0, 1, "", " ", "x", "off", "full", "tail", " FULL ", "12345", "1234",
  "123456789", " 123456789 ", "0123456", "123456789012345678901", "telegram:123456789", "123456789:42",
  "-1001234567890", "telegram:-100123:1:2", "C0123ABC", "C01\n23", "a".repeat(130), "feishu", "lark", "Lark",
  "open_id", "user_id", "union_id", "email", "none", "lookup", "manual", "unknown", 5, 10, 15, 30, 60, 7, "15",
  "cli_a1b2c3d4e5f6a7b8", "12345678901234567", "123456789012345678", "1234567890123456789012", [], {}];
function probeObjects(defaults) {
  const objects = [undefined, null, [], "x", {}, { ...defaults }, { ...defaults, extra: 1 }];
  for (const key of Object.keys(defaults)) {
    for (const value of PROBES) {
      const object = { ...defaults };
      if (value === undefined) delete object[key]; else object[key] = value;
      objects.push(object);
    }
  }
  return objects;
}
const clean = (value) => JSON.parse(JSON.stringify(value === undefined ? null : value));
function recordSettings(name, defaults, normalize, validate, extra = {}) {
  const cases = probeObjects(defaults).map((input) => ({
    input: clean(input),
    absent: input === undefined,
    normalized: clean(normalize(input)),
    valid: validate(input).status === "ok",
  }));
  return { defaults: clean(defaults), cases, ...extra };
}
{
  const tg = require(src("telegram-approval-settings.js"));
  const tokens = ["", " ", "123:abc", "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcd", "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef",
    " 123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef ", "abc:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef", "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabc!ef",
    "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ_-cdef"].map((token) => [token, tg.validateTelegramBotToken(token).status === "ok", tg.maskTelegramBotToken(token)]);
  const keys = PROBES.filter((v) => typeof v === "string").map((v) => [v, tg.normalizeTelegramSessionKey(v), tg.isValidTelegramUserId(v)]);
  console.log("telegram settings", write("telegram-settings.json", recordSettings("tgApproval", tg.cloneDefaultTelegramApproval(),
    tg.normalizeTelegramApproval, tg.validateTelegramApproval, { tokens, keys })));
}
{
  const slack = require(src("slack-notify-settings.js"));
  const webhooks = ["", "https://hooks.slack.com/services/T/B/x", "http://hooks.slack.com/services/T/B/x",
    "https://hooks.slack.com.evil.example/x", "https://evil-slack.com/x", "https://hooks.slack.com@evil.example/x",
    "https://HOOKS.SLACK.COM/services/x", " https://hooks.slack.com/services/T/B/x ", "https://hooks.slack.com/a\nb",
    "https://hooks.slack.com:8443/services/x", "https://user:pw@hooks.slack.com/x", "hooks.slack.com/services/x", "nope"]
    .map((url) => [url, slack.isValidWebhookUrl(url)]);
  const botTokens = ["", "xoxb-12345678", "xoxb-1234567", "xoxp-123456789", "xoxe-123456789", " xoxb-123456789 ",
    "xoxb-1234_5678", "xoxb-123\n456789"].map((token) => [token, slack.isValidBotToken(token)]);
  const transports = [];
  for (const webhookUrl of [undefined, "", "https://hooks.slack.com/services/T/B/x", "https://evil.example/x"]) {
    for (const botToken of [undefined, "xoxb-123456789", "xoxp-123456789"]) {
      for (const channelId of ["", "C0123", "C01\n23"]) {
        const config = { enabled: true, channelId };
        const secrets = { webhookUrl, botToken };
        const d = slack.describeTransport(config, secrets);
        const r = slack.readiness(config, secrets);
        transports.push({ config, secrets: clean(secrets), transport: d.transport, reason: d.reason, ready: r.ready, readyReason: r.reason || null });
      }
    }
  }
  console.log("slack settings", write("slack-settings.json", recordSettings("slackNotify", slack.cloneDefaultSlackNotify(),
    slack.normalizeSlackNotify, slack.validateSlackNotify, { webhooks, botTokens, transports })));
}

{
  const fs = require(src("feishu-approval-settings.js"));
  const { classifyFeishuApprovalRecipient } = require(src("feishu-approval-recipient.js"));
  const base = fs.cloneDefaultFeishuApproval();
  const bindings = [];
  for (const approverId of ["", "ou_abc", " ou_abc "]) {
    for (const approverSource of [undefined, "none", "lookup", "manual", "unknown", "bad"]) {
      for (const approverBoundPlatform of [undefined, "", "feishu", "lark", "x"]) {
        for (const approverBoundAppId of [undefined, "", "cli_a1", " cli_a1 ", "c".repeat(300)]) {
          for (const idType of ["open_id", "user_id"]) {
            const value = { ...base, approverId, idType };
            if (approverSource !== undefined) value.approverSource = approverSource; else delete value.approverSource;
            if (approverBoundPlatform !== undefined) value.approverBoundPlatform = approverBoundPlatform; else delete value.approverBoundPlatform;
            if (approverBoundAppId !== undefined) value.approverBoundAppId = approverBoundAppId; else delete value.approverBoundAppId;
            bindings.push({ input: clean(value), absent: false, normalized: clean(fs.normalizeFeishuApproval(value)),
              valid: fs.validateFeishuApproval(value).status === "ok" });
          }
        }
      }
    }
  }
  const ready = [];
  const configs = [
    { ...base, enabled: true, approverId: "ou_abc", approverSource: "lookup", approverBoundPlatform: "feishu", approverBoundAppId: "cli_a1" },
    { ...base, enabled: true, platform: "lark", approverId: "ou_abc", approverSource: "manual", approverBoundPlatform: "lark", approverBoundAppId: "cli_a1" },
    { ...base, enabled: true, approverId: "ou_abc", approverSource: "manual", approverBoundPlatform: "feishu", approverBoundAppId: "cli_other" },
    { ...base, enabled: true, approverId: "ou_abc", approverSource: "manual", approverBoundPlatform: "lark", approverBoundAppId: "cli_a1" },
    { ...base, enabled: true, approverId: "ou_abc" },
    { ...base, enabled: true },
    { ...base, enabled: false },
    { ...base, enabled: true, idType: "nope" },
  ];
  for (const config of configs) {
    for (const appId of ["", "cli_a1", " cli_a1 ", "bad id"]) {
      for (const appSecret of ["", "s3cret"]) {
        for (const credentialPlatform of ["", "feishu", "lark", "LARK "]) {
          const secrets = { appId, appSecret, credentialPlatform };
          const r = fs.readiness(config, secrets);
          ready.push({ config, secrets, ready: r.ready, reason: r.reason || null });
        }
      }
    }
  }
  const recipients = [];
  for (const value of ["", "  ", "a@b.c", " me@example.com ", "a@b@c", "@b", "a b@c", "ou_abc", "ou_", "ou_a b",
    "ou_a\u0007", "on_abc", "123", "ou_\u200b"]) {
    for (const idType of ["open_id", "user_id", "union_id", "bad"]) {
      recipients.push({ value, idType, result: classifyFeishuApprovalRecipient(value, idType) });
    }
  }
  const file = recordSettings("feishuApproval", base, fs.normalizeFeishuApproval, fs.validateFeishuApproval, { ready, recipients });
  file.cases.push(...bindings);
  console.log("feishu settings", write("feishu-settings.json", file));
}

// --- remote approval payloads (permission.js) ----------------------------------------------
const initPermission = require(src("permission.js"));
const { classifyPermissionInteraction } = require(src("permission-automation-policy.js"));
const { prepareElicitationToolInput } = require(src("server-permission-utils.js"));
const noop = () => {};
function payloadOf(lang, entry, cwd) {
  const seen = [];
  const client = {
    isEnabled: () => true,
    requestApproval: (payload) => { seen.push({ kind: "approval", payload }); return new Promise(noop); },
    requestElicitation: (payload) => { seen.push({ kind: "elicitation", payload }); return new Promise(noop); },
  };
  const perm = initPermission({
    focusTerminalForSession: noop, getSettingsSnapshot: () => ({}), isAgentPermissionsEnabled: () => true,
    getBubblePolicy: () => ({ enabled: true, autoCloseMs: 0 }), getPetWindowBounds: () => null,
    getNearestWorkArea: () => ({ x: 0, y: 0, width: 1920, height: 1080 }), getHitRectScreen: () => null,
    getHudReservedOffset: () => 0, guardAlwaysOnTop: noop, reapplyMacVisibility: noop, permDebugLog: null,
    repositionUpdateBubble: noop, win: null, bubbleFollowPet: false, petHidden: false, doNotDisturb: false,
    hideBubbles: false, subscribeShortcuts: noop, reportShortcutFailure: noop, clearShortcutFailure: noop,
    sessions: new Map([["sid", { cwd }]]), lang, getTelegramApprovalClient: () => client,
  });
  const full = {
    res: { writableEnded: false, destroyed: false, on: noop, removeListener: noop, end: noop, writeHead: noop, destroy: noop },
    abortHandler: noop, suggestions: [], sessionId: "sid", bubble: null, hideTimer: null,
    resolvedSuggestion: null, createdAt: Date.now(), agentId: "claude-code", ...entry,
  };
  if (full.toolName === "AskUserQuestion") full.toolInput = prepareElicitationToolInput(full.toolInput).displayInput;
  full.interaction = classifyPermissionInteraction({ agentId: full.agentId, eventKind: "permission", toolName: full.toolName });
  perm.pendingPermissions.push(full);
  const started = perm.maybeStartRemoteApproval(full);
  return { started, sent: seen[0] || null };
}
const suggestion = { type: "addRules", destination: "localSettings", behavior: "allow", rules: [{ toolName: "Bash", ruleContent: "npm test" }] };
const PAYLOADS = [
  { name: "description", entry: { toolName: "Bash", toolInput: { command: "npm test -- --token sk-1234567890123456", description: "Run project tests for chat 987654321 and telegram:123456789" } } },
  { name: "suggestions", entry: { toolName: "Bash", toolInput: { command: "npm test", description: "Run tests" }, suggestions: [suggestion, { type: "setMode", mode: "acceptEdits", destination: "localSettings" }, { type: "setMode", mode: "plan" }, { type: "setMode", mode: "weird-mode-name-that-is-long" }, { type: "addRules", behavior: "deny", rules: [{ toolName: "Write" }] }, { type: "addRules", rules: [{}] }, { type: "addRules", behavior: "deny" }, suggestion, { type: "other" }] } },
  { name: "codex no suggestions", entry: { agentId: "codex", toolName: "Bash", toolInput: { description: "x" }, suggestions: [suggestion] } },
  { name: "codebuddy suggestions", entry: { agentId: "codebuddy", toolName: "Bash", toolInput: { description: "x" }, suggestions: [suggestion] } },
  { name: "summary field", entry: { toolName: "Bash", toolInput: { summary: "  the\nsummary\t\there  " } } },
  { name: "reason field", entry: { toolName: "Bash", toolInput: { reason: "because" } } },
  { name: "write path", entry: { toolName: "Write", toolInput: { file_path: "/Users/me/project/src/secret.rs", content: "SECRET" } } },
  { name: "windows path", entry: { toolName: "Edit", toolInput: { filePath: "C:\\work\\a\\b.txt" } } },
  { name: "glob", entry: { toolName: "Glob", toolInput: { pattern: "src/**/*.rs" } } },
  { name: "grep never", entry: { toolName: "Grep", toolInput: { pattern: "customer@example.com" } } },
  { name: "url", entry: { toolName: "WebFetch", toolInput: { url: "https://user:pass@example.com/a/b?token=x#frag" } } },
  { name: "bad url", entry: { toolName: "WebFetch", toolInput: { url: "not a url" } } },
  { name: "nothing", entry: { toolName: "Write", toolInput: { content: "x" } } },
  { name: "no tool", entry: { toolName: "", toolInput: { description: "d" } } },
  { name: "long", entry: { toolName: "Bash", toolInput: { description: "word ".repeat(80) } } },
  { name: "dollar", entry: { toolName: "Glob", toolInput: { pattern: "$$ $& $' a" } } },
  { name: "mcp", entry: { toolName: "mcp__server__tool", toolInput: { description: "do it" } } },
  { name: "passthrough", entry: { toolName: "TaskCreate", toolInput: { description: "x" } } },
  { name: "question", entry: { toolName: "AskUserQuestion", toolInput: { description: "pick", questions: [{ question: "Which one?", header: "H", options: [{ label: "A", description: "first" }, { label: "B" }], multiSelect: false }] } } },
  { name: "plan", entry: { toolName: "ExitPlanMode", toolInput: { plan: "do things" } } },
];
const payloads = [];
for (const lang of ["en", "pt-BR"]) {
  for (const { name, entry } of PAYLOADS) {
    for (const cwd of ["D:\\work\\project-alpha", "/home/me/proj/", ""]) {
      payloads.push({ lang, name, cwd, entry, ...payloadOf(lang, JSON.parse(JSON.stringify(entry)), cwd) });
    }
  }
}
console.log("payloads", write("payloads.json", payloads));

// --- Slack messages (slack-message-format.js) ------------------------------------------------
const slackFormat = require(src("slack-message-format.js"));
const SLACK_COMPLETIONS = [
  { id: "s1", badge: "done", displayTitle: "Fix the build", agentId: "claude-code", displayFolder: "/Users/me/proj" },
  { id: "s2", badge: "interrupted", displayTitle: "", agentId: "codex", cwd: "C:\\work\\alpha\\" },
  { id: "s3", badge: "done", displayTitle: "ping <!channel> & <@U123> > all", agentId: "a<b", displayFolder: "x&y", host: "mac<1>" },
  { id: "s4", badge: "done", displayTitle: "token sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789 here" },
  { id: "s5", badge: "done", displayTitle: "t".repeat(200), displayFolder: "" },
  { id: "s6", badge: "done", displayTitle: "  ", agentId: "", host: "" },
  { id: "s7", badge: "done", displayTitle: "ctl\u0001\u0007x\r\ny", agentId: "gemini-cli" },
  { id: "s8", badge: "done", displayTitle: "😀".repeat(80) },
  { id: "s9", badge: "interrupted", displayTitle: "&".repeat(800), displayFolder: "/a/b/" },
];
const slackQuestions = [
  { header: "Pick", question: "Which <one>?", options: [{ label: "A" }, { label: "B & C" }, "plain"] },
  { header: "", question: "No header", options: [] },
  { header: "h".repeat(120), question: "q".repeat(300), options: Array.from({ length: 8 }, (_, i) => ({ label: `opt ${i}` })) },
  { question: "x" },
  { header: "five", question: "f", options: [{ label: "" }, { label: "   " }, { label: "ok" }] },
  { header: "six", question: "s" },
  { header: "seven", question: "s" },
];
const SLACK_PERMISSIONS = [
  { kind: "approval", actionTarget: "desktop", title: "Claude Code wants to run Bash", toolName: "Bash", agentId: "claude-code", folder: "proj", summary: "Description: run tests" },
  { kind: "approval", actionTarget: "remote", title: "x <!here> & y", toolName: "a&b", agentId: "c<d", folder: "", summary: "" },
  { kind: "approval", actionTarget: "desktop", title: "", toolName: "", agentId: "", folder: "/a/b/c", summary: "key sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789" },
  { kind: "approval", actionTarget: "desktop", title: "t", toolName: "Bash", agentId: "codex", folder: "f", summary: "s".repeat(4000) },
  { kind: "question", actionTarget: "desktop", title: "Claude Code needs input", detail: "", agentId: "claude-code", folder: "proj", questions: slackQuestions.slice(0, 2) },
  { kind: "question", actionTarget: "remote", title: "x", detail: "", agentId: "", folder: "", questions: slackQuestions },
  { kind: "question", actionTarget: "desktop", title: "x", detail: "", agentId: "codex<", folder: "a&b", questions: [] },
  { kind: "question", actionTarget: "desktop", title: "x", detail: "", agentId: "a", folder: "b", questions: [{ header: "many", question: "m", options: Array.from({ length: 5 }, (_, i) => ({ label: `${"w".repeat(79)}${i}` })) }] },
];
const slack = [];
for (const lang of ["en", "pt-BR"]) {
  for (const entry of SLACK_COMPLETIONS) {
    slack.push({ lang, kind: "completion", entry, message: slackFormat.buildCompletionMessage(entry, { lang }) });
  }
  for (const payload of SLACK_PERMISSIONS) {
    slack.push({ lang, kind: "permission", payload, message: slackFormat.buildPermissionMessage(payload, { lang }) });
  }
  slack.push({ lang, kind: "test", message: slackFormat.buildTestMessage({ lang }) });
}
console.log("slack", write("slack-format.json", slack));

// --- Feishu cards (feishu-approval-client.js; the Lark SDK is only loaded to connect) -------------
const feishu = require(src("feishu-approval-client.js"));
const { createTranslator } = require(src("i18n.js"));
const feishuCards = [];
const OUTCOMES = ["allow", "deny", "terminal", "no-decision", "suggestion:0", { decision: "allow", source: "desktop" },
  { decision: "deny", source: "feishu" }, { decision: "terminal", source: "remote" }, { decision: "allow", actionLabel: "Allowed *bold*" }];
const Q_OUTCOMES = ["terminal", "elicitation-submit", "no-decision", { decision: "elicitation-submit", source: "feishu" },
  { decision: "terminal", source: "desktop" }];
const extraQuestions = { title: "Claude Code needs input", detail: "", agentId: "claude-code", folder: "proj", questions: [
  { question: "First?", header: "One", multiSelect: false, options: [{ label: "A", description: "a" }, { label: "B *b*" }] },
  { question: "Second [x](y)?", header: "", multiSelect: true, options: [{ label: "x" }, { label: "y" }, { label: "z" }] },
  { question: "Free text", header: "Three", options: [] },
] };
for (const lang of ["en", "pt-BR"]) {
  const t = createTranslator(() => lang);
  for (const platform of ["feishu", "lark"]) {
    const ctx = { t, platform };
    for (const p of payloads.filter((x) => x.lang === lang && x.sent && x.cwd === "/home/me/proj/")) {
      const payload = p.sent.payload;
      if (p.sent.kind === "approval") {
        feishuCards.push({ lang, platform, kind: "approval", payload, card: feishu.buildApprovalCard(payload, { requestId: "fs_1" }, ctx) });
        for (const outcome of OUTCOMES) {
          feishuCards.push({ lang, platform, kind: "status", payload, outcome, card: feishu.buildStatusCard(payload, outcome, ctx) });
        }
      }
    }
    for (const payload of [extraQuestions, ...payloads.filter((x) => x.lang === lang && x.sent && x.sent.kind === "elicitation").slice(0, 1).map((x) => x.sent.payload)]) {
      for (const [questionIndex, answers] of [[0, {}], [1, { 0: "A" }], [2, { 0: "B *b*", 1: "x, y, other" }], [9, {}], [1, { 1: "y, typed" }]]) {
        feishuCards.push({ lang, platform, kind: "question", payload, questionIndex, answers,
          card: feishu.buildElicitationCard(payload, { requestId: "fsq_1", questionIndex, answers }, ctx) });
      }
      for (const outcome of Q_OUTCOMES) {
        feishuCards.push({ lang, platform, kind: "question-status", payload, outcome, card: feishu.buildElicitationStatusCard(payload, outcome, ctx) });
      }
    }
  }
}
const op = { operator: { open_id: "ou_me", user_id: "u_me" } };
const EVENTS = [
  { ...op, action: { value: { requestId: "fs_1", decision: "allow" } } },
  { ...op, action: { value: JSON.stringify({ requestId: "fs_1", decision: "suggestion:2" }) } },
  { ...op, action: { value: { requestId: "fs_1", decision: "suggestion:x" } } },
  { ...op, action: { value: { requestId: "fs_1", decision: "maybe" } } },
  { ...op, action: { value: { decision: "allow" } } },
  { ...op, action: { value: "not json" } },
  { open_id: "ou_top", action: { value: { requestId: "fs_1", decision: "deny" } } },
  { action: { value: { requestId: "fs_1", decision: "terminal" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 0, final: false }, form_value: { q_0: "1" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 1, final: true }, form_value: { q_1: ["0", "2", "9"], q_1_other: "typed" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 2, final: true }, form_value: { q_2_other: "  free  " } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 2, final: true }, input_value: "typed in" } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 0, final: true }, form_value: {} } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 0 }, form_value: { q_0: ["1", "1"], q_0_other: "B *b*" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 7 }, form_value: { q_7: "0" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-back", questionIndex: 2 } } },
  { ...op, action: { value: { requestId: "fsq_1", decision: "terminal" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "other" } } },
  { ...op, action: { value: { requestId: "fsq_1", kind: "elicitation-step", questionIndex: 1, final: true }, form_value: { q_1: [{ value: "1" }, { text: { content: "2" } }] } } },
];
const normalizedQuestions = feishu.normalizeElicitationPayload(extraQuestions).questions;
const feishuEvents = EVENTS.map((event) => ({ event,
  approval: feishu.normalizeActionEvent(event, "open_id"),
  approvalUser: feishu.normalizeActionEvent(event, "user_id"),
  question: feishu.normalizeElicitationActionEvent(event, normalizedQuestions, "open_id") }));
console.log("feishu cards", write("feishu-cards.json", { cards: feishuCards, events: feishuEvents, questions: extraQuestions }));

// Discord presence: settings, and the activity text (the images differ by design: this app
// hosts no art, so it names assets the owner uploads to their own Discord application).
{
  const ds = require(src("discord-presence-settings.js"));
  const rpc = require(src("discord-presence-rpc.js"));
  const settings = recordSettings("discordPresence", ds.cloneDefaultDiscordPresence(), ds.normalizeDiscordPresence,
    ds.validateDiscordPresence, {
      ids: ["", "123", "12345678901234567", "123456789012345678901", " 1234-5678-9012-3456-7 ", "abc12345678901234567890"]
        .map((id) => [id, ds.normalizeDiscordPresence({ applicationId: id }).applicationId,
          ds.validateDiscordPresence({ applicationId: id }).status === "ok"]),
      ready: [null, { enabled: true }, { enabled: true, applicationId: "12345678901234567" }, { enabled: false, applicationId: "12345678901234567" }]
        .map((config) => { const r = ds.readiness(config, ""); return [config, r.ready, r.reason || null, r.appId || null]; }),
    });
  const STATES = ["idle", "thinking", "working", "executing", "juggling", "carrying", "sweeping", "notification",
    "attention", "error", "sleeping", "mini-working", "mini-idle", "roam", "yawning", ""];
  const sessions = [];
  for (const state of STATES) {
    for (const extra of [{}, { badge: "done" }, { badge: "interrupted" }, { requiresCompletionAck: true }]) {
      sessions.push({ state, agentId: "claude-code", cwd: "/Users/me/projects/clawd", ...extra });
    }
  }
  sessions.push({ state: "working", agentId: "codex", cwd: "C:\\Users\\me\\repo" });
  sessions.push({ state: "working", agentId: "custom-app:foo", agentName: "Foo", cwd: "/x/" });
  sessions.push({ state: "working", agentName: "Named", displayFolder: "" , cwd: "/secret" });
  sessions.push({ state: "working", agentId: "claude-code", displayFolder: "/a/" + "\u00e9".repeat(200) });
  sessions.push({ state: "thinking", agentId: "unknown-agent", cwd: "/p/q" });
  const activities = [];
  for (const session of sessions) {
    for (const showProject of [false, true]) {
      const a = rpc.buildPresencePayload(session, { privacyShowProject: showProject });
      activities.push({ session, showProject, details: a.details, state: a.state,
        coarse: rpc.toCoarseState(session.state), image: rpc.resolvePresenceState(session) });
    }
  }
  const picks = [
    [], [{ state: "idle" }, { state: "working" }], [{ state: "working", headless: true }, { state: "thinking" }],
    [{ state: "sleeping" }], [{ state: "error", hiddenFromHud: true }, { state: "idle" }],
    [{ state: "juggling" }, { state: "carrying" }], [{ state: "attention" }, { state: "notification" }],
    [{ state: "executing" }, { state: "working" }],
  ].map((list) => { const best = rpc.pickDominantSession({ sessions: list }); return [list, best ? list.indexOf(best) : null]; });
  const frame = rpc.encodeFrame(1, { cmd: "SET_ACTIVITY", nonce: "n" }).toString("hex");
  console.log("discord", write("discord.json", { settings, activities, picks, frame }));
}

process.exit(0);
