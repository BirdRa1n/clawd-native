// Records what the original's hook scripts post for invented events, for hooks/test/agent-hook.test.js.
// Each script runs as a program, in a temporary home whose ~/.clawd/runtime.json points at a fake
// server here; the fake server answers as the original's app does and keeps every body.
// Usage: node tools/record-agent-hooks.cjs ../clawd-on-desk [agent-id ...]
"use strict";
const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");
const { spawn } = require("child_process");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const only = new Set(process.argv.slice(3));
const { getAllAgents } = require(path.join(upstream, "agents/registry.js"));
const OUT = path.join(__dirname, "../hooks/test/traces");

// Fields that depend on the machine, the clock or the process tree.
const DROP = /(_pid|^pid_chain|^editor|^host$|^process_|^windows_|^headless|^source_|^agent_pid|^tmux|^terminal|^wsl|^session_recovery|^timestamp|^ts$|^received_at|^cwd$|^orca)/;

const CWD = "/work/demo-project";

// What each agent's hook reads, as its script expects it. `snake` is the common shape.
function snake(event, extra = {}) {
  return {
    hook_event_name: event,
    session_id: "s-1",
    cwd: CWD,
    tool_name: "Bash",
    tool_input: { command: "ls" },
    prompt: "secret words",
    ...extra,
  };
}

const AGENTS = {
  "antigravity-cli": { script: "antigravity-hook.js", stdin: (event) => ({
    hookEventName: event, conversationId: "s-1", workspacePaths: [CWD], toolName: "run_command",
    toolInput: { command: "ls" },
  }) },
  codebuddy: { script: "codebuddy-hook.js" },
  // Says everything in its environment, with its own event names.
  codewhale: {
    script: "codewhale-hook.js",
    events: ["session_start", "message_submit", "tool_call_before", "tool_call_after", "mode_change", "on_error", "session_end"],
    stdin: () => ({}),
    env: () => ({ DEEPSEEK_SESSION_ID: "s-1", DEEPSEEK_WORKSPACE: CWD, DEEPSEEK_TOOL_NAME: "Bash", DEEPSEEK_MODE: "compact" }),
  },
  codex: { script: "codex-hook.js", stdin: (event) => snake(event, { turn_id: "t-1", model: "gpt-5" }) },
  "copilot-cli": { script: "copilot-hook.js", stdin: () => ({
    sessionId: "s-1", cwd: CWD, toolName: "bash", toolArgs: "{\"command\":\"ls\"}", timestamp: 1,
    notificationType: "permission_prompt",
  }) },
  "cursor-agent": { script: "cursor-hook.js", stdin: (event) => ({
    hook_event_name: event, conversation_id: "s-1", workspace_roots: [CWD], tool_name: "Shell",
    cursor_version: "1.0",
  }) },
  "gemini-cli": { script: "gemini-hook.js" },
  "grok-build": { script: "grok-hook.js", stdin: (event) => ({
    hook_event_name: event, sessionId: "s-1", cwd: CWD, toolName: "bash", promptId: "p-1",
  }) },
  "kimi-cli": { script: "kimi-hook.js" },
  "kiro-cli": { script: "kiro-hook.js" },
  "kiro-desktop": { script: "kiro-desktop-hook.js" },
  kirocrew: { script: "kirocrew-hook.js" },
  minimax: { script: "minimax-hook.js" },
  qoder: { script: "qoder-hook.js" },
  qoderwork: { script: "qoderwork-hook.js" },
  "qwen-code": { script: "qwen-code-hook.js" },
  qwenwork: { script: "qwenwork-hook.js" },
  reasonix: { script: "reasonix-hook.js", stdin: (event) => ({ event, sessionId: "s-1", cwd: CWD, toolName: "bash" }) },
  traecode: { script: "traecode-hook.js" },
  workbuddy: { script: "workbuddy-hook.js" },
  zcode: { script: "zcode-hook.js" },
};

function startServer(seen) {
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (chunk) => { body += chunk; });
    req.on("end", () => {
      let parsed = null;
      try { parsed = JSON.parse(body); } catch {}
      seen.push({ path: req.url, body: parsed });
      res.setHeader("x-clawd-server", "clawd-on-desk");
      res.setHeader("Content-Type", "application/json");
      // A permission request gets no decision: the hook must leave it to the agent.
      res.end(req.url.startsWith("/permission") ? "{}" : "ok");
    });
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

function run(script, argv, stdin, home, extraEnv = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [script, ...argv], {
      env: { HOME: home, PATH: process.env.PATH, USERPROFILE: home, TMPDIR: home, ...extraEnv },
      stdio: ["pipe", "pipe", "ignore"],
    });
    let stdout = "";
    child.stdout.on("data", (chunk) => { stdout += chunk; });
    const timer = setTimeout(() => child.kill("SIGKILL"), 15_000);
    child.on("close", (code) => { clearTimeout(timer); resolve({ code, stdout: stdout.trim() }); });
    child.stdin.end(JSON.stringify(stdin));
  });
}

function clean(body) {
  if (!body || typeof body !== "object") return body;
  const out = {};
  for (const key of Object.keys(body).sort()) {
    if (DROP.test(key) || body[key] === undefined || body[key] === null) continue;
    out[key] = body[key];
  }
  return out;
}

async function record(agent, home, seen) {
  const spec = AGENTS[agent.id];
  const script = path.join(upstream, "hooks", spec.script);
  const events = spec.events || Object.keys(agent.eventMap || {});
  const cases = [];
  for (const event of events) {
    const stdin = (spec.stdin || snake)(event);
    seen.length = 0;
    const env = spec.env ? spec.env(event) : {};
    const result = await run(script, [event], stdin, home, env);
    // Hooks may post after they print; give a late request a moment.
    await new Promise((resolve) => setTimeout(resolve, 50));
    cases.push({
      argv: [event],
      env,
      stdin,
      stdout: result.stdout,
      // A GET of /state is the original probing for the app, not an event.
      posts: seen.filter((s) => s.path === "/state" && s.body).map((s) => clean(s.body)),
      asked_permission: seen.some((s) => s.path.startsWith("/permission")),
    });
  }
  return cases;
}

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-record-hooks-"));
  const seen = [];
  const server = await startServer(seen);
  fs.mkdirSync(path.join(home, ".clawd"), { recursive: true });
  fs.writeFileSync(path.join(home, ".clawd", "runtime.json"),
    JSON.stringify({ app: "clawd-on-desk", port: server.address().port, ownerPid: process.pid }));
  try {
    for (const agent of getAllAgents()) {
      if (!AGENTS[agent.id] || (only.size && !only.has(agent.id))) continue;
      const cases = await record(agent, home, seen);
      const file = path.join(OUT, `${agent.id}.json`);
      fs.writeFileSync(file, JSON.stringify({ upstream: `hooks/${AGENTS[agent.id].script}`, cases }, null, 2) + "\n");
      console.log(`${agent.id}: ${cases.length} events, ${cases.filter((c) => c.posts.length).length} posted`);
    }
  } finally {
    server.close();
    fs.rmSync(home, { recursive: true, force: true });
  }
}

main();
