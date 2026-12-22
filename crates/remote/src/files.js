// Runs on the other computer: reads the agents' files, or writes them if they are still as read.
const fs = require("fs");
const os = require("os");
const path = require("path");
const asked = ASKED;
// The home folder, or the folder in it that has the tools' settings of one profile.
const account = os.homedir();
const home = path.join(account, asked.root);
const MAX = 5 * 1024 * 1024;
const OURS = ".clawd-native";

/** The text, `null` if there is no file. Fails if it is not something we can give back. */
function read(file) {
  let bytes;
  try {
    if (fs.statSync(file).size > MAX) throw new Error(`${file} is too big`);
    bytes = fs.readFileSync(file);
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
  const text = bytes.toString("utf8");
  if (!Buffer.from(text).equals(bytes)) throw new Error(`${file} is not UTF-8`);
  return text;
}

function readAll(names) {
  const files = [];
  const folders = new Set();
  for (const name of names) {
    const top = name.split("/")[0];
    // A tool of the account gets a folder in the profile's.
    if (!fs.existsSync(path.join(home, top)) && !fs.existsSync(path.join(account, top))) continue;
    folders.add(top);
    const folder = path.dirname(name);
    let found = [];
    try {
      found = fs.readdirSync(path.join(home, folder));
      folders.add(folder);
    } catch {}
    const base = path.basename(name);
    // The file, and what we left beside it. Codex has a second file.
    const others = top === ".codex" ? [base, "config.toml"] : [base];
    for (const item of found) {
      if (!others.some((other) => item === other || item.startsWith(`${other}${OURS}`))) continue;
      files.push({ path: `${folder}/${item}`, text: read(path.join(home, folder, item)) });
    }
  }
  return { home, folders: [...folders], files };
}

function writeAll(writes, clean) {
  for (const { path: name, before, ours } of writes) {
    if (!ours && read(path.join(home, name)) !== (before ?? null)) return { changed: name };
  }
  for (const { path: name, text, private: secret, ours, runs } of writes) {
    let file = path.join(home, name);
    if (text === null) {
      fs.rmSync(file, { force: true });
      continue;
    }
    if (ours) fs.mkdirSync(path.join(home, OURS), { recursive: true, mode: 0o700 });
    fs.mkdirSync(path.dirname(file), { recursive: true });
    let mode = runs ? 0o700 : 0o600;
    try {
      // The link stays; what it leads to changes.
      file = fs.realpathSync(file);
      mode = fs.statSync(file).mode & 0o777;
    } catch {}
    if (secret) mode &= 0o700;
    const draft = `${file}.${process.pid}.tmp`;
    try {
      fs.writeFileSync(draft, text, { mode, flag: "wx" });
      fs.chmodSync(draft, mode);
      fs.renameSync(draft, file);
    } catch (error) {
      fs.rmSync(draft, { force: true });
      throw error;
    }
  }
  if (clean) {
    // Only our own names: an app of its own there keeps the rest.
    fs.rmSync(path.join(home, OURS, "remote.json"), { force: true });
    if (!fs.existsSync(path.join(home, OURS, "settings.json"))) {
      const hooks = path.join(home, OURS, "hooks");
      let names = [];
      try {
        names = fs.readdirSync(hooks);
      } catch {}
      const made = /^(clawd-native-[a-z-]+\.(js|sh)|claude-statusline-before\.json)$/;
      for (const name of names) if (made.test(name)) fs.rmSync(path.join(hooks, name));
      for (const folder of [hooks, path.join(home, OURS)]) {
        try {
          fs.rmdirSync(folder);
        } catch {}
      }
    }
  }
  if (clean && asked.root) {
    // The logins there are the owner's; only what starts the tools goes.
    for (const name of ["claude", "codex", "copilot"]) fs.rmSync(path.join(home, "bin", name), { force: true });
    for (const folder of [path.join(home, "bin"), home]) {
      try {
        fs.rmdirSync(folder);
      } catch {}
    }
  }
  return {};
}

/** Hermes Agent: our plugin in it and in each of its profiles, turned on by its own command. */
function hermes({ enable, plugin, marker, files }) {
  const { spawnSync } = require("child_process");
  const named = (process.env.HERMES_HOME || "").trim();
  const root = path.isAbsolute(named) ? named : path.join(account, ".hermes");
  if (!fs.existsSync(root)) return {};
  const folderIn = (place) => path.join(place, "plugins", plugin);
  let profiles = [];
  try {
    profiles = fs.readdirSync(path.join(root, "profiles")).sort().map((name) => path.join(root, "profiles", name));
  } catch {}
  const isUsed = (place) => fs.existsSync(path.join(place, "config.yaml")) || fs.existsSync(folderIn(place));
  const places = [root, ...profiles.filter(isUsed)];
  const isOurs = (place) => fs.existsSync(path.join(folderIn(place), marker));
  const path_ = [path.join(account, ".local/bin"), "/usr/local/bin", "/opt/homebrew/bin", process.env.PATH || ""].join(":");
  const own = path.join(root, "hermes-agent/venv/bin/hermes");
  const program = fs.existsSync(own) ? own : "hermes";
  const turn = (place, verb) => {
    const env = { ...process.env, PATH: path_, HERMES_HOME: place };
    const done = spawnSync(program, ["plugins", verb, plugin], { env, timeout: 15000, encoding: "utf8" });
    if (done.status === 0) return null;
    const words = `${done.stderr || done.stdout || (done.error && done.error.message) || "it failed"}`;
    return words.trim().split("\n").pop().slice(0, 300);
  };
  let failed = null;
  let changed = false;
  if (enable) {
    for (const place of places) {
      const folder = folderIn(place);
      let stat = null;
      try {
        stat = fs.lstatSync(folder);
      } catch {}
      if (stat && (stat.isSymbolicLink() || !isOurs(place))) return { failed: `${folder} is not ours` };
    }
  }
  for (const place of places) {
    const folder = folderIn(place);
    if (enable) {
      fs.mkdirSync(folder, { recursive: true });
      // The marker first: what follows it is ours to take away.
      for (const [name, text] of [...files].reverse()) fs.writeFileSync(path.join(folder, name), text);
      failed = turn(place, "enable") || failed;
      changed = true;
    } else if (isOurs(place)) {
      failed = turn(place, "disable") || failed;
      for (const [name] of files) fs.rmSync(path.join(folder, name), { force: true });
      const cache = path.join(folder, "__pycache__");
      try {
        for (const name of fs.readdirSync(cache)) if (name.startsWith("__init__.")) fs.rmSync(path.join(cache, name));
      } catch {}
      for (const empty of [cache, folder]) {
        try {
          fs.rmdirSync(empty);
        } catch {}
      }
      changed = true;
    }
  }
  return failed ? { failed } : { done: changed };
}

let answer;
try {
  if (asked.hermes) answer = hermes(asked.hermes);
  else answer = asked.write ? writeAll(asked.write, asked.clean) : readAll(asked.read);
} catch (error) {
  answer = { error: String(error.message) };
}
process.stdout.write(`\nclawd-native-answer:${JSON.stringify(answer)}\n`);
