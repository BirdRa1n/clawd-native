// Memory and CPU of several running apps, measured in the same windows of time.
// Usage: node tools/compare-apps.cjs <windows> <seconds> <out.json> <name>=<pid> ...
// Each app is its process and every descendant. CPU is in % of one core; memory is the sum of
// each process's physical footprint, the "Memory" of Activity Monitor. WindowServer is the whole
// display server, with every other app in it.
const { execFileSync } = require("node:child_process");
const { writeFileSync } = require("node:fs");

const [windows, seconds, out, ...apps] = process.argv.slice(2);
if (!apps.length) {
  console.error("Usage: node tools/compare-apps.cjs <windows> <seconds> <out.json> <name>=<pid> ...");
  process.exit(2);
}
const run = (program, ...args) => execFileSync(program, args, { encoding: "utf8" });
const sleep = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
const toSeconds = (text) => {
  const [days, clock] = text.includes("-") ? text.split("-") : [0, text];
  return clock.split(":").reduce((total, part) => total * 60 + Number(part), 0) + days * 86400;
};

function processes() {
  const all = new Map();
  for (const line of run("ps", "-axo", "pid=,ppid=,rss=,cputime=,comm=").split("\n")) {
    const found = line.match(/^\s*(\d+)\s+(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/);
    if (found) {
      const [, pid, parent, rss, cpu, name] = found;
      all.set(+pid, { parent: +parent, rss: rss / 1024, cpu: toSeconds(cpu), name });
    }
  }
  return all;
}
function family(all, root) {
  if (!all.has(root)) throw new Error(`process ${root} is not running`);
  const pids = [root];
  for (const pid of pids) for (const [child, { parent }] of all) if (parent === pid) pids.push(child);
  return pids;
}
function footprint(pid) {
  const [, size, unit] = run("footprint", String(pid)).match(/phys_footprint:\s+([\d.]+) (\w+)/);
  return size * { B: 1 / 1048576, KB: 1 / 1024, MB: 1, GB: 1024 }[unit];
}
const idleSeconds = () =>
  Number(run("ioreg", "-c", "IOHIDSystem", "-d", "4").match(/"HIDIdleTime" = (\d+)/)[1]) / 1e9;

const roots = apps.map((app) => [app.split("=")[0], Number(app.split("=")[1])]);
const samples = [];
for (let index = 0; index < Number(windows); index++) {
  const before = processes();
  const start = process.hrtime.bigint();
  sleep(seconds * 1000);
  const after = processes();
  const took = Number(process.hrtime.bigint() - start) / 1e9;
  const sample = { at: new Date().toISOString(), inputIdle: idleSeconds(), apps: {} };
  for (const [pid, { name, cpu }] of after)
    if (name.endsWith("/WindowServer")) sample.windowServer = ((cpu - before.get(pid).cpu) * 100) / took;
  for (const [name, root] of roots) {
    const pids = family(after, root);
    sample.apps[name] = {
      processes: pids.length,
      cpu: pids.reduce((sum, pid) => sum + after.get(pid).cpu - (before.get(pid)?.cpu ?? 0), 0) * 100 / took,
      memory: pids.reduce((sum, pid) => sum + footprint(pid), 0),
      rss: pids.reduce((sum, pid) => sum + after.get(pid).rss, 0),
    };
  }
  samples.push(sample);
}
writeFileSync(out, JSON.stringify(samples, null, 1));

const summary = (values) => {
  const v = [...values].sort((a, b) => a - b);
  const middle = (v[(v.length - 1) >> 1] + v[v.length >> 1]) / 2;
  return `${middle.toFixed(2)} (${v[0].toFixed(2)} to ${v.at(-1).toFixed(2)})`;
};
console.log("median (range)");
for (const [name] of roots)
  for (const what of ["processes", "cpu", "memory", "rss"])
    console.log(`${name} ${what}: ${summary(samples.map((sample) => sample.apps[name][what]))}`);
console.log(`WindowServer: ${summary(samples.map((sample) => sample.windowServer))}`);
console.log(`seconds since the last input: ${samples.map((sample) => sample.inputIdle.toFixed(0)).join(" ")}`);
