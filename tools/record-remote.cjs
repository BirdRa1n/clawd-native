// Records the original's rules for SSH profiles and errors, for crates/remote/tests/profile.rs.
// Usage: node tools/record-remote.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");
const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const profile = require(path.join(upstream, "src/remote-ssh-profile.js"));
const runtime = require(path.join(upstream, "src/remote-ssh-runtime.js"));

const good = { id: "a", label: "Work", host: "box", remoteForwardPort: 23333, autoStartCodexMonitor: false, connectOnLaunch: false };
const changes = [
  {}, { id: "" }, { id: "local" }, { id: "a b" }, { id: "a".repeat(64) }, { id: "a".repeat(65) }, { id: 3 },
  { label: "" }, { label: "é".repeat(100) }, { label: "é".repeat(101) }, { label: "a\nb" }, { label: "😀".repeat(51) },
  { host: "" }, { host: "me@box" }, { host: "me@box.example.com" }, { host: "-oProxyCommand=x" }, { host: "me@-x" },
  { host: "a@b@c" }, { host: "box;ls" }, { host: "box ls" }, { host: "caixá" }, { host: "10.0.0.1" }, { host: "::1" },
  { host: "a".repeat(255) }, { host: "a".repeat(256) }, { host: "_x" }, { host: "@box" }, { host: "me@" },
  { port: null }, { port: 1 }, { port: 0 }, { port: 65535 }, { port: 65536 }, { port: 22.5 }, { port: "22" },
  { identityFile: null }, { identityFile: "" }, { identityFile: "/k/id key" }, { identityFile: "k/id" }, { identityFile: "-x" },
  { identityFile: "/k\n" }, { identityFile: 5 }, { remoteForwardPort: 23337 }, { remoteForwardPort: 23338 },
];
const errors = [
  "me@box: Permission denied (publickey,password).", "Host key verification failed.",
  "Error: remote port forwarding failed for listen port 23333", "command-line: line 0: Bad configuration option: x",
  "no such identity: /k: No such file or directory", "Warning: Identity file /k not accessible: No such file.",
  "ssh: Could not resolve hostname box: nodename nor servname provided", "ssh: connect to host box port 22: Connection refused",
  "ssh: connect to host box port 22: Connection timed out", "Connection reset by 10.0.0.1 port 22",
  "ssh: connect to host box port 22: Network is unreachable", "client_loop: send disconnect: Broken pipe",
  "ssh: connect to host box port 22: Operation timed out", "something else", "", "PERMISSION DENIED",
];
const out = {
  profiles: changes.map((change) => {
    const value = { ...good, ...change };
    return { profile: value, ok: profile.validateProfile(value).status === "ok" };
  }),
  errors: errors.map((text) => ({ text, ...runtime.classifyStderr(text), hint: undefined })),
  waits: [0, 1, 2, 3, 4, 5, 6].map((n) => runtime.BACKOFF_SCHEDULE_MS[Math.min(n, runtime.BACKOFF_SCHEDULE_MS.length - 1)]),
};
fs.writeFileSync(path.join(__dirname, "../crates/remote/tests/remote_cases.json"), JSON.stringify(out, null, 1) + "\n");
console.log(`${out.profiles.length} profiles (${out.profiles.filter((p) => p.ok).length} accepted), ${out.errors.length} errors`);
