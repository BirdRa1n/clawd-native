// Records the original's meeting mode (src/meeting-mode.js), for crates/core/tests/meeting.rs:
// what it hides, sleeps, shows and wakes, and when it ends, in a list of stories.
// Usage: node tools/record-meeting.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { createMeetingModeController, MEETING_MODE_DURATIONS_MIN } = require(path.join(upstream, "src/meeting-mode.js"));

// Each step: start(minutes) | end | override | check | at(ms) (the clock, and any timer due) |
// hide | show | sleep | wake (the owner, outside meeting mode) | busy(bool).
const STORIES = {
  "plain": [["start", 30], ["at", 1_799_999], ["at", 1_800_000]],
  "ended early": [["start", 60], ["at", 10_000], ["end"]],
  "already asleep": [["sleep"], ["start", 30], ["at", 1_800_000]],
  "already hidden": [["hide"], ["start", 30], ["end"]],
  "already both": [["sleep"], ["hide"], ["start", 120], ["end"]],
  "extended": [["start", 30], ["at", 600_000], ["start", 120], ["at", 1_800_000], ["at", 7_800_000]],
  "the owner wakes it": [["start", 30], ["at", 1000], ["wake"], ["override"], ["at", 1_800_000]],
  "the owner shows the pet": [["start", 30], ["show"], ["override"], ["at", 1_800_000]],
  "woken by hand, then ends": [["start", 30], ["wake"], ["at", 1_800_000]],
  "shown by hand, then ends": [["start", 30], ["show"], ["at", 1_800_000]],
  "busy at the start": [["busy", true], ["start", 30], ["busy", false], ["start", 30], ["end"]],
  "busy at the end": [["start", 30], ["busy", true], ["at", 1_800_000], ["at", 1_800_250], ["busy", false], ["at", 1_800_500]],
  "slept through": [["start", 30], ["check"], ["at", 5_000_000, "no-timer"], ["check"]],
  "nothing to end": [["end"], ["override"], ["check"]],
  "bad minutes": [["start", 0], ["start", -5], ["start", "x"], ["start", 0.5], ["end"]],
  "end twice": [["start", 30], ["end"], ["end"]],
};

function play(steps) {
  let now = 0;
  let timer = null; // { at, fn }
  let busy = false;
  const world = { hidden: false, dnd: false };
  const log = [];
  const controller = createMeetingModeController({
    hidePet: () => { world.hidden = true; log.push("hide-pet"); },
    showPet: () => { world.hidden = false; log.push("show-pet"); },
    isPetHidden: () => world.hidden,
    enableDnd: () => { world.dnd = true; log.push("sleep"); },
    disableDnd: () => { world.dnd = false; log.push("wake"); },
    isDnd: () => world.dnd,
    isBusy: () => busy,
    now: () => now,
    setTimeout: (fn, delay) => { timer = { at: now + delay, fn }; return timer; },
    clearTimeout: (t) => { if (timer === t) timer = null; },
  });
  const out = [];
  for (const [op, arg, flag] of steps) {
    log.length = 0;
    let result;
    switch (op) {
      case "start": result = controller.start(arg); break;
      case "end": result = controller.end("menu"); break;
      case "override": result = controller.noteUserOverride("pet-shown"); break;
      case "check": result = controller.checkExpiry(); break;
      case "busy": busy = arg; break;
      case "hide": world.hidden = true; break;
      case "show": world.hidden = false; break;
      case "sleep": world.dnd = true; break;
      case "wake": world.dnd = false; break;
      case "at": {
        now = arg;
        // A timer that sleeps with the machine does not fire: "no-timer".
        while (flag !== "no-timer" && timer && timer.at <= now) {
          const due = timer;
          timer = null;
          due.fn();
        }
        break;
      }
      default: throw new Error(op);
    }
    const state = controller.getState();
    out.push({
      op, arg: arg === undefined ? null : arg, flag: flag || null,
      result: result === undefined ? null : result,
      did: [...log],
      active: state.active, ends_at: state.endsAt,
      hidden: world.hidden, dnd: world.dnd,
      timer: timer ? timer.at : null,
    });
  }
  return out;
}

const stories = Object.entries(STORIES).map(([name, steps]) => ({ name, steps: play(steps) }));
const target = path.resolve(__dirname, "../crates/core/tests/meeting_cases.json");
fs.writeFileSync(target, JSON.stringify({ durations: MEETING_MODE_DURATIONS_MIN, stories }, null, 1) + "\n");
console.log(`${stories.length} stories`);
