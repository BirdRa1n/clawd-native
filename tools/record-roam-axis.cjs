// Records where the original's free roam walks to when it moves along one axis at a time
// (`roamConstrainAxis`), for crates/core/tests/roam_axis.rs.
// Usage: node tools/record-roam-axis.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const WORK = { x: 0, y: 25, width: 1440, height: 875 };
const WINDOWS = [
  [600, 300, 240, 240],
  [0, 25, 240, 240],
  [1200, 660, 240, 240],
  [600, 20, 240, 240],
  [250, 300, 1000, 240],
];
const AREAS = [
  null,
  { left: 0, top: 0, right: 0.3, bottom: 1 },
  { left: 0.5, top: 0.5, right: 1, bottom: 1 },
  { left: 0.4, top: 0, right: 0.55, bottom: 0.3 },
];
const RANDOMS = [[0, 0.1], [0.4, 0.9], [0.5, 0.2], [0.9, 0.5], [0.2, 0.47], [0.7, 0.5]];

/** Runs one walk with a clock that jumps, and returns where it ended, or null without one. */
function walk(source, window, area, randoms) {
  let now = 0;
  let timers = [];
  let bounds = { x: window[0], y: window[1], width: window[2], height: window[3] };
  let turn = 0;
  const math = Object.create(Math);
  math.random = () => randoms[turn++ % randoms.length];
  const module = { exports: {} };
  vm.runInNewContext(source, {
    module,
    console,
    Math: math,
    Date: { now: () => now },
    setTimeout: (run, wait) => { timers.push({ run, at: now + wait }); return timers.at(-1); },
    clearTimeout: (timer) => { timers = timers.filter((own) => own !== timer); },
    Number,
  });
  let state = "idle";
  const roam = module.exports({
    win: { isDestroyed: () => false },
    getPetWindowBounds: () => bounds,
    getNearestWorkArea: () => WORK,
    applyPetWindowBounds: (next) => { bounds = next; },
    getCurrentState: () => state,
    currentState: state,
    applyState: (next) => { state = next; },
    setState: (next) => { state = next; },
    pendingPermissions: [],
    ...(area ? { roamFence: { get: () => ({ active: true, ...area }), refresh() {} } } : {}),
  });
  roam.setEnabled(true);
  roam.setConstrainAxis(true);
  roam.tick();
  if (timers.length !== 1) throw new Error("the walk was not planned");
  const first = timers.shift();
  now = first.at;
  first.run();
  if (!roam.isRoamAnimating()) return null;
  while (roam.isRoamAnimating()) {
    now += 1_000_000;
    timers.shift().run();
  }
  return [bounds.x, bounds.y];
}

function main() {
  const folder = process.argv[2] && path.resolve(process.argv[2]);
  if (!folder) throw new Error("usage: node tools/record-roam-axis.cjs <path to clawd-on-desk>");
  const source = fs.readFileSync(path.join(folder, "src", "roam.js"), "utf8");
  const cases = [];
  for (const window of WINDOWS) {
    for (const area of AREAS) {
      for (const random of RANDOMS) {
        cases.push({ window, area, random, to: walk(source, window, area, random) });
      }
    }
  }
  const work = [WORK.x, WORK.y, WORK.width, WORK.height];
  const out = path.join(__dirname, "..", "crates", "core", "tests", "roam_axis_cases.json");
  fs.writeFileSync(out, `${JSON.stringify({ work, cases })}\n`);
  console.log(`${cases.length} walks, ${cases.filter((it) => it.to).length} with a place to go`);
}

main();
