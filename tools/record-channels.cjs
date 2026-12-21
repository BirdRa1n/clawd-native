// Records the original's remote-channel rules for crates/channels/tests.
// Usage: node tools/record-channels.cjs ../clawd-on-desk
// Only modules without npm dependencies are run; the rest is ported from the original's tests.
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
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
process.exit(0);
