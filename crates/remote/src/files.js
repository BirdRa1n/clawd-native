// Runs on the other computer: reads the agents' files, or writes them if they are still as read.
const fs = require("fs");
const os = require("os");
const path = require("path");
const asked = ASKED;
const home = os.homedir();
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
    if (!fs.existsSync(path.join(home, top))) continue;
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
  for (const { path: name, text, private: secret, ours } of writes) {
    let file = path.join(home, name);
    if (text === null) {
      fs.rmSync(file, { force: true });
      continue;
    }
    if (ours) fs.mkdirSync(path.join(home, OURS), { recursive: true, mode: 0o700 });
    fs.mkdirSync(path.dirname(file), { recursive: true });
    let mode = 0o600;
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
      for (const name of names) if (/^clawd-native-[a-z-]+\.js$/.test(name)) fs.rmSync(path.join(hooks, name));
      for (const folder of [hooks, path.join(home, OURS)]) {
        try {
          fs.rmdirSync(folder);
        } catch {}
      }
    }
  }
  return {};
}

let answer;
try {
  answer = asked.write ? writeAll(asked.write, asked.clean) : readAll(asked.read);
} catch (error) {
  answer = { error: String(error.message) };
}
process.stdout.write(`\nclawd-native-answer:${JSON.stringify(answer)}\n`);
