// Records the original's macOS terminal focus, for crates/core/tests/focus.rs: the app bundle it
// opens, the processes it looks at, its AppleScript, its tmux commands and its throttle.
// Every command is caught by a fake child_process; nothing is run.
// Usage: node tools/record-focus.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { loadFocusWithMock } = require(path.join(upstream, "test/helpers/load-focus-with-mock"));
const { tmuxSocketFromEnv } = require(path.join(upstream, "hooks/shared-process.js"));

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// A fake system: `comm` and `tty` per pid, tmux panes, and which commands fail.
function fakeSystem(system) {
  const calls = [];
  function execFile(cmd, args, opts, cb) {
    if (typeof opts === "function") { cb = opts; opts = {}; }
    calls.push({ cmd, args: [...args], timeout: opts && opts.timeout });
    const reply = (out, err = null) => { if (cb) cb(err, out, ""); };
    const pids = () => String(args[args.indexOf("-p") + 1] || "").split(",").map(Number);
    if (cmd === "ps" && args.includes("pid=,comm=")) {
      return reply(pids().filter((p) => system.comm[p]).map((p) => `${p} ${system.comm[p]}`).join("\n") + "\n");
    }
    if (cmd === "ps" && args.includes("pid=,tty=")) {
      return reply(pids().map((p) => `${p} ${(system.tty || {})[p] || "??"}`).join("\n") + "\n");
    }
    if (cmd === "ps" && args.includes("comm=")) return reply(`${pids().map((p) => system.comm[p] || "").join("\n")}\n`);
    if (cmd === "/usr/bin/open" && system.openFails) return reply("", Object.assign(new Error("x"), { code: 1 }));
    if (cmd === "/usr/bin/tmux" && args.includes("list-panes")) return reply(system.panes || "");
    if (cmd === "osascript" && system.osascript) return reply(system.osascript);
    reply("");
  }
  return { calls, execFile };
}

const VSCODE = "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper";
const ITERM = "/Applications/iTerm.app/Contents/MacOS/iTerm2";
const TERMINAL = "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal";

const SCENES = [
  { name: "vscode", source: 28428, chain: [31413, 30713, 29515, 28428],
    comm: { 31413: "claude", 30713: "/bin/zsh", 28428: VSCODE } },
  { name: "terminal app", source: 500, chain: [100, 200, 500],
    comm: { 100: "claude", 200: "-zsh", 500: TERMINAL } },
  { name: "bundle found on a later candidate", source: 900, chain: [100, 900, 950],
    comm: { 100: "claude", 900: "/opt/homebrew/bin/wezterm-gui", 950: "/Applications/WezTerm.app/Contents/MacOS/wezterm-gui" } },
  { name: "no bundle", source: 4242, chain: [4242], comm: { 4242: "/opt/homebrew/bin/wezterm-gui" } },
  { name: "no bundle, no gui", source: 4242, chain: [4242], osascript: "no-gui-process\n",
    comm: { 4242: "/opt/homebrew/bin/tmux" } },
  { name: "open fails", source: 28428, chain: [28428], openFails: true, comm: { 28428: VSCODE } },
  { name: "source gone", source: 777, chain: [100, 777], comm: { 100: "claude" } },
  { name: "chain with repeats and junk", source: 500, chain: [500, 0, -3, 200, 200, 300, 400],
    comm: { 500: TERMINAL } },
  { name: "iterm", source: 4242, chain: [30713, 4242], comm: { 30713: "-zsh", 4242: ITERM },
    tty: { 30713: "ttys003" } },
  { name: "iterm, tty past the first", source: 11940, chain: [16199, 16197, 16196, 12235, 12225, 12174, 11940],
    comm: { 11940: ITERM }, tty: { 16196: "ttys011", 12235: "ttys012" } },
  { name: "iterm, no tty", source: 4242, chain: [30713, 4242], comm: { 4242: ITERM } },
  { name: "iterm with quotes in tty", source: 4242, chain: [30713, 4242], comm: { 4242: ITERM },
    tty: { 30713: 'tty"x\\y' } },
  { name: "tmux", source: 300, chain: [100, 200, 300],
    comm: { 100: "zsh", 200: "tmux", 300: TERMINAL }, panes: "100 @3 %7 work\n",
    tmuxSocket: "/private/tmp/tmux-501/default", tmuxClient: "/dev/ttys004" },
  { name: "tmux, named socket", source: 300, chain: [100, 200, 300],
    comm: { 100: "zsh", 200: "/opt/homebrew/bin/tmux", 300: TERMINAL }, panes: "100 @3 %7 my session\n",
    tmuxSocket: "work" },
  { name: "tmux, default socket name", source: 300, chain: [100, 200, 300],
    comm: { 100: "zsh", 200: "tmux", 300: TERMINAL }, panes: "100 @3 %7 s\n", tmuxSocket: "default" },
  { name: "tmux, pane not listed", source: 300, chain: [100, 200, 300],
    comm: { 100: "zsh", 200: "tmux", 300: TERMINAL }, panes: "999 @3 %7 s\n" },
  { name: "tmux, nested", source: 300, chain: [100, 150, 200, 250, 300],
    comm: { 100: "zsh", 150: "tmux", 200: "zsh", 250: "tmux", 300: TERMINAL },
    panes: "200 @1 %1 outer\n100 @2 %2 inner\n" },
  { name: "tmux, bad client", source: 300, chain: [100, 200, 300],
    comm: { 100: "zsh", 200: "tmux", 300: TERMINAL }, panes: "100 @3 %7 s\n", tmuxClient: "-x" },
  { name: "no source", source: null, chain: [100], comm: { 100: "claude" } },
];

async function recordScene(scene) {
  const system = fakeSystem(scene);
  const { initFocus, cleanup } = loadFocusWithMock(system.execFile, { platform: "darwin" });
  const focus = initFocus({ focusLog() {} });
  focus.__test.__setTmuxBin("/usr/bin/tmux");
  const reason = focus.focusTerminalWindow({
    sourcePid: scene.source, pidChain: scene.chain, cwd: "", sessionId: "s",
    tmuxSocket: scene.tmuxSocket, tmuxClient: scene.tmuxClient,
  }).reason;
  await sleep(700);
  focus.cleanup();
  cleanup();
  // Only what can be compared: who is asked about, what is opened, the scripts and tmux.
  const kept = system.calls.filter((c) =>
    c.cmd === "/usr/bin/open" || c.cmd === "/usr/bin/tmux"
    || (c.cmd === "osascript" && /System Events|iTerm2/.test(c.args.join(" ")))
    || (c.cmd === "ps" && (c.args.includes("pid=,comm=") || c.args.includes("pid=,tty="))));
  return { name: scene.name, scene, reason, calls: kept };
}

// The terminals with tabs of their own: Ghostty, cmux, Orca, herdr, Superset and the editors.
// `replies` answers a command by the first words that match; the home folder is a temporary one.
const GHOSTTY = "/Applications/Ghostty.app/Contents/MacOS/ghostty";
const CMUX_TUI = "/Applications/cmux.app/Contents/Resources/bin/cmux-tui";
const TERM = `term_${"a1".repeat(16)}`;
const TAB = `tab_${"b2".repeat(16)}`;
const orcaList = (terminals) => JSON.stringify({ ok: true, result: { terminals } });
const PANES = [
  { name: "ghostty by tty", source: 9, chain: [1, 2, 9], cwd: "/w/a", comm: { 9: GHOSTTY }, tty: { 2: "ttys003" },
    replies: [["whose tty", "ok-tty"]] },
  { name: "ghostty by pid", source: 9, chain: [1, 2, 9], cwd: "/w/a", comm: { 9: GHOSTTY }, tty: { 2: "ttys003" },
    replies: [["whose tty", "unsupported-tty:-1728"], ["whose pid", "ok-pid"]] },
  { name: "ghostty by folder", source: 9, chain: [1, 2, 9], cwd: '/w/a "b"', comm: { 9: GHOSTTY },
    replies: [["whose pid", "miss-pid"], ["set stoneTerminal", "direct:T1"], ["focus (item 1", "ok-cwd"]] },
  { name: "ghostty in another tab", source: 9, chain: [1, 9], cwd: "/w/a", comm: { 9: GHOSTTY },
    replies: [["whose pid", "miss-pid"], ["set stoneTerminal", "via:S1|T2"], ["whose id", ""], ["set targetId", "ok-id"]] },
  { name: "ghostty, tab gone meanwhile", source: 9, chain: [1, 9], cwd: "/w/a", comm: { 9: GHOSTTY },
    replies: [["whose pid", "miss-pid"], ["set stoneTerminal", "via:S1|T2"], ["set targetId", "miss-id"]] },
  { name: "ghostty without a folder", source: 9, chain: [1, 9], comm: { 9: GHOSTTY } },
  { name: "cmux by panel", source: 9, chain: [1, 2, 9], comm: { 9: "/Applications/cmux.app/Contents/MacOS/cmux" },
    tty: { 2: "ttys003" }, cmux: true, replies: [["mdfind", "/Apps/cmux.app\n"]] },
  { name: "cmux by workspace", source: 9, chain: [1, 2, 9], comm: { 9: "/Applications/cmux.app/Contents/MacOS/cmux" },
    tty: { 2: "ttys003" }, cmux: true, fails: ["focus-panel"] },
  { name: "cmux by script", source: 9, chain: [1, 2, 9], comm: { 9: "/Applications/cmux.app/Contents/MacOS/cmux" },
    tty: { 2: "ttys003" }, cmux: true, fails: ["focus-panel", "select-workspace"] },
  { name: "cmux, tty unknown", source: 9, chain: [1, 2, 9], comm: { 9: "/Applications/cmux.app/Contents/MacOS/cmux" },
    tty: { 2: "ttys009" }, cmux: true },
  { name: "cmux 2", source: 9, chain: [1, 9], comm: { 9: CMUX_TUI }, terminal: TERM, socket: "/tmp/c.sock",
    replies: [["caller show", JSON.stringify({ content_kind: "terminal", content_id: TERM, id: TAB })]] },
  { name: "cmux 2, another terminal", source: 9, chain: [1, 9], comm: { 9: CMUX_TUI }, terminal: TERM,
    replies: [["caller show", JSON.stringify({ content_kind: "terminal", content_id: "x", id: TAB })]] },
  { name: "orca", source: 9, chain: [1, 9], comm: { 9: "launcher" }, orca: "t1:l2",
    replies: [["terminal list", orcaList([{ tabId: "t1", leafId: "l1", handle: "h1" }, { tabId: "t1", leafId: "l2", handle: "h2" }])],
      ["terminal switch", '{"ok":true}']] },
  { name: "orca by folder", source: 9, chain: [1, 9], comm: {}, orca: "t1:l2", cwd: "/w/a/sub",
    replies: [["terminal list", orcaList([{ tabId: "x", leafId: "y", handle: "h1", worktreePath: "/w" },
      { tabId: "x", leafId: "z", handle: "h2", worktreePath: "/w/a/" }])], ["terminal switch", '{"ok":true}']] },
  { name: "orca, two in the folder", source: 9, chain: [1, 9], comm: {}, orca: "t1:l2", cwd: "/w/a",
    replies: [["terminal list", orcaList([{ tabId: "x", leafId: "y", handle: "h1", worktreePath: "/w/a" },
      { tabId: "x", leafId: "z", handle: "h2", worktreePath: "/w/a" }])]] },
  { name: "orca, refused", source: 9, chain: [1, 9], comm: {}, orca: "t1:l2",
    replies: [["terminal list", orcaList([{ tabId: "t1", leafId: "l2", handle: "h2" }])],
      ["terminal switch", '{"ok":false,"error":{"code":"terminal_handle_stale"}}']] },
  { name: "herdr", source: 9, chain: [1, 9], comm: { 9: TERMINAL }, herdr: "w5:p4", socket: "/tmp/h.sock" },
  { name: "superset", source: 9, chain: [1, 9], comm: { 9: "/Applications/Superset.app/Contents/MacOS/Superset" },
    cwd: "/w/it's", superset: [".superset", ".superset-dev", ".supersetx"], replies: [["superset-dev/local.db", "ws-1\n"]] },
  { name: "superset, another terminal", source: 9, chain: [1, 9], comm: { 9: TERMINAL }, cwd: "/w/a", superset: [".superset"] },
];

async function recordPane(scene) {
  const home = fs.mkdtempSync(path.join(require("os").tmpdir(), "clawd-focus-"));
  const savedHome = process.env.HOME;
  process.env.HOME = home;
  for (const dir of scene.superset || []) {
    fs.mkdirSync(path.join(home, dir));
    fs.writeFileSync(path.join(home, dir, "local.db"), "");
  }
  if (scene.cmux) {
    const dir = path.join(home, "Library/Application Support/cmux");
    fs.mkdirSync(dir, { recursive: true });
    const data = { windows: [{}, { tabManager: { workspaces: [{ workspaceId: "W1", panels: [{ ttyName: "ttys001", id: "P1" }] },
      { workspaceId: "W2", panels: [{ ttyName: "ttys003", id: 'P"2' }] }] } }] };
    fs.writeFileSync(path.join(dir, "session-a.json"), JSON.stringify(data));
    fs.writeFileSync(path.join(dir, "session-b.json"), "{");
  }
  const system = fakeSystem(scene);
  const calls = [];
  const execFile = (cmd, args, opts, cb) => {
    const line = [cmd, ...args].join(" ");
    const known = (scene.replies || []).find(([words]) => line.includes(words));
    const failed = (scene.fails || []).some((words) => line.includes(words));
    const call = { cmd, args: args.map((arg) => arg.split(home).join("~")), timeout: opts && opts.timeout };
    const env = opts && opts.env;
    if (env) call.env = Object.fromEntries(Object.entries(env).filter(([key]) => /^(CMUX|HERDR)_/.test(key)));
    calls.push(call);
    if (failed) return cb(Object.assign(new Error("x"), { code: 1 }), "", "");
    if (known) return cb(null, known[1], "");
    system.execFile(cmd, args, opts, cb);
  };
  // The program of cmux 2 is only looked for on disk.
  const exists = fs.existsSync;
  fs.existsSync = (file) => String(file).endsWith("bin/cmux") || exists(file);
  const saved = process.env.CMUX_LEFT;
  process.env.CMUX_LEFT = "over";
  const { initFocus, cleanup } = loadFocusWithMock(execFile, { platform: "darwin" });
  const focus = initFocus({ focusLog() {} });
  focus.__test.__setTmuxBin("");
  focus.focusTerminalWindow({
    sourcePid: scene.source, pidChain: scene.chain, cwd: scene.cwd || "", sessionId: "s",
    orcaPaneKey: scene.orca, herdrPaneId: scene.herdr, herdrSocket: scene.herdr && scene.socket,
    cmuxTerminalId: scene.terminal, cmuxSocket: scene.terminal && scene.socket,
  });
  // The longest wait between two of its steps is 600 ms.
  for (let seen = -1; seen !== calls.length;) { seen = calls.length; await sleep(750); }
  focus.cleanup();
  cleanup();
  fs.existsSync = exists;
  if (saved === undefined) delete process.env.CMUX_LEFT;
  process.env.HOME = savedHome;
  fs.rmSync(home, { recursive: true });
  // Not the questions to `ps`, nor the raise of the app, which the other scenes have.
  const kept = calls.filter((c) => c.cmd !== "ps" && !/System Events/.test(c.args.join(" "))
    && !(c.cmd === "/usr/bin/open" && c.args.length === 1 && !/Orca/.test(c.args[0])));
  return { name: scene.name, scene, calls: kept };
}

// The throttle: a list of (time, key) requests; `hold` keeps `open` from finishing.
async function recordThrottle(name, steps) {
  const realNow = Date.now;
  let now = 1_000_000;
  Date.now = () => now;
  const opens = [];
  const execFile = (cmd, args, opts, cb) => {
    if (typeof opts === "function") { cb = opts; }
    if (cmd === "ps") return cb(null, args.join(" ").includes("pid=,comm=")
      ? String(args[args.indexOf("-p") + 1]).split(",").map((p) => `${p} /Applications/T${p}.app/Contents/MacOS/t`).join("\n") : "", "");
    if (cmd === "/usr/bin/open") {
      opens.push({ at: now, bundle: args[0], done: () => cb(null, "", "") });
      return;
    }
    cb(null, "", "");
  };
  const { initFocus, cleanup } = loadFocusWithMock(execFile, { platform: "darwin" });
  const focus = initFocus({ focusLog() {} });
  const out = [];
  for (const step of steps) {
    now = 1_000_000 + step.at;
    if (step.finish) {
      const open = opens.find((o) => !o.finished);
      if (open) { open.finished = true; open.done(); }
      out.push({ at: step.at, finish: true });
      continue;
    }
    if (step.wait) {
      // Lets the original's timer run at the time it asked for.
      await sleep(0);
      continue;
    }
    const reason = focus.focusTerminalWindow({ sourcePid: step.pid, pidChain: [step.pid], sessionId: step.session, agentId: "claude-code" }).reason;
    out.push({ at: step.at, session: step.session, reason });
  }
  focus.cleanup();
  cleanup();
  Date.now = realNow;
  return { name, steps: out, opened: opens.map((o) => ({ at: o.at - 1_000_000, bundle: o.bundle })) };
}

(async () => {
  const bundles = [
    VSCODE, ITERM, TERMINAL, "/Applications/Claude.app/Contents/MacOS/Claude", "/bin/zsh", "claude",
    "/Users/x/my.app/bin/tool", "", "  /Applications/A.app/Contents/MacOS/a  ", "/A.app/Contents/",
    ".app/Contents/x", "/x/.app/Contents/y", "/Applications/Ok.app/Contents", "/Apps/B.app/Contents/Frameworks/C.app/Contents/MacOS/c",
  ];
  const { initFocus, cleanup } = loadFocusWithMock(() => {}, { platform: "darwin" });
  const t = initFocus({}).__test;
  cleanup();
  const bundleCases = bundles.map((comm) => ({ comm, bundle: t.extractMacAppBundlePath(comm) }));
  const ttys = ["30713 ttys003\n", "1 ??\n2 ttys001\n", "1 ?\n", "", "  1   ttys009  \n2 ttys010\n", "garbage\n1 ttys002"];
  const ttyCases = ttys.map((ps) => ({ ps, tty: t.findFirstValidTty(ps) }));
  const sockets = ["/private/tmp/tmux-501/default", "default", "work", "my-socket.1", "a b", "", "  /x  ",
    "/x\ny", "x".repeat(65), "x".repeat(64), "../x", 5, null];
  const clients = ["/dev/ttys004", "-x", "client 1", "a:b/c.d-e_f", "", "x".repeat(257), "x".repeat(256), "%3", 7];
  const requestCases = [];
  for (const tmuxSocket of sockets) requestCases.push({ tmuxSocket, got: t.normalizeFocusRequest({ tmuxSocket }).tmuxSocket });
  for (const tmuxClient of clients) requestCases.push({ tmuxClient, got: t.normalizeFocusRequest({ tmuxClient }).tmuxClient });
  for (const pidChain of [[1, 2, 2, 3], [0, -1, 2.7, "4", "x", null], [], "1,2", null]) {
    requestCases.push({ pidChain, got: t.normalizeFocusRequest({ pidChain }).pidChain });
  }
  const envCases = [];
  const saved = process.env.TMUX;
  for (const tmux of ["/private/tmp/tmux-501/default,1234,0", "default,1,0", "/x", "", " /a/b ,1,2", "/a\nb,1"]) {
    process.env.TMUX = tmux;
    envCases.push({ tmux, socket: tmuxSocketFromEnv() });
  }
  if (saved === undefined) delete process.env.TMUX; else process.env.TMUX = saved;

  const scenes = [];
  for (const scene of SCENES) scenes.push(await recordScene(scene));

  const panes = [];
  for (const scene of PANES) panes.push(await recordPane(scene));

  const throttles = [
    await recordThrottle("same session twice", [
      { at: 0, session: "a", pid: 10 }, { at: 0, finish: true }, { at: 500, session: "a", pid: 10 }]),
    await recordThrottle("same session after the cooldown", [
      { at: 0, session: "a", pid: 10 }, { at: 0, finish: true }, { at: 1500, session: "a", pid: 10 }]),
    await recordThrottle("another session in the cooldown", [
      { at: 0, session: "a", pid: 10 }, { at: 0, finish: true }, { at: 500, session: "b", pid: 20 },
      { at: 600, session: "c", pid: 30 }]),
    await recordThrottle("while the first is opening", [
      { at: 0, session: "a", pid: 10 }, { at: 1600, session: "b", pid: 20 }, { at: 1700, session: "c", pid: 30 },
      { at: 1800, finish: true }]),
    await recordThrottle("same while opening, after the cooldown", [
      { at: 0, session: "a", pid: 10 }, { at: 1600, session: "a", pid: 10 }, { at: 1800, finish: true }]),
  ];

  const target = path.resolve(__dirname, "../crates/core/tests/focus_cases.json");
  const data = { bundles: bundleCases, ttys: ttyCases, requests: requestCases, env: envCases, scenes, panes, throttles };
  fs.writeFileSync(target, JSON.stringify(data, null, 1) + "\n");
  console.log(`${bundleCases.length} bundles, ${scenes.length} scenes, ${panes.length} panes, ${throttles.length} throttles`);
  process.exit(0);
})();
