// Records how the original drops and throws the pet, for crates/core/tests/gravity.rs.
// A fake clock and timer drive `src/gravity.js`, so every frame's time is known.
// Usage: node tools/record-gravity.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const initGravity = require(path.join(upstream, "src/gravity.js"));
const {
  measureReleaseVelocity,
  getThrowVelocity,
  advanceThrow,
  getSpinTurnMs,
  getSpinRotation,
} = initGravity;

// The work area of a display; the pet rests anywhere inside it.
const WORK = { x: 0, y: 25, width: 1440, height: 800 };
const SIZE = { width: 240, height: 240 };

function clamp(x, y, width, height, area) {
  return {
    x: Math.min(Math.max(x, area.x), area.x + area.width - width),
    y: Math.min(Math.max(y, area.y), area.y + area.height - height),
  };
}

// One fall from `start` with frames `delays` ms apart (the last repeats).
// `events` interrupts it: { at: frame index, what: "catch" | "suspend" }.
function run(start, velocity, delays, events = [], work = WORK, size = SIZE) {
  let clock = 1000;
  let timer = null;
  const out = [];
  const bounds = { ...start, ...size };
  const ctx = {
    win: { isDestroyed: () => false },
    dragLocked: false,
    getPetWindowBounds: () => ({ ...bounds }),
    getEffectiveCurrentPixelSize: () => ({ ...size }),
    getNearestWorkArea: () => work,
    clampToScreenVisual: (x, y, w, h, options) => clamp(x, y, w, h, options.workArea),
    applyPetWindowBounds: (b) => {
      bounds.x = b.x;
      bounds.y = b.y;
      out.push({ t: clock, place: [b.x, b.y] });
    },
  };
  const realSetTimeout = global.setTimeout;
  const realClearTimeout = global.clearTimeout;
  global.setTimeout = (fn) => {
    timer = fn;
    return 1;
  };
  global.clearTimeout = () => {
    timer = null;
  };
  try {
    const gravity = initGravity(ctx, {
      now: () => clock,
      enabled: true,
      setRotation: (degrees) => out.push({ t: clock, rotation: degrees }),
    });
    const started = gravity.startFall(
      (landed, landing) => out.push({ t: clock, end: landed ? landing.intensity : null }),
      velocity,
    );
    let frame = 0;
    while (timer && frame < 2000) {
      const event = events.find((e) => e.at === frame);
      if (event && event.what === "catch") ctx.dragLocked = true;
      if (event && event.what === "suspend") gravity.suspend();
      clock += delays[Math.min(frame, delays.length - 1)];
      const fn = timer;
      timer = null;
      if (fn) fn();
      frame += 1;
    }
    return { work, start, velocity: velocity || null, started, frames: out };
  } finally {
    global.setTimeout = realSetTimeout;
    global.clearTimeout = realClearTimeout;
  }
}

const EVEN = [16];
const UNEVEN = [16, 17, 15, 40, 16, 5, 33, 16, 100, 16];

const falls = [
  ["drop_from_top", { x: 300, y: 25 }, null, EVEN],
  ["drop_short", { x: 300, y: 580 }, null, EVEN],
  ["drop_one_point", { x: 300, y: 584 }, null, EVEN],
  ["on_the_floor", { x: 300, y: 585 }, null, EVEN],
  ["below_the_floor", { x: 300, y: 700 }, null, EVEN],
  ["drop_uneven_frames", { x: 300, y: 60 }, null, UNEVEN],
  ["drop_40", { x: 300, y: 545 }, null, EVEN],
  ["drop_200", { x: 300, y: 385 }, null, EVEN],
  ["throw_right", { x: 300, y: 300 }, { x: 1800, y: -600 }, EVEN],
  ["throw_left_wall", { x: 300, y: 300 }, { x: -2600, y: -200 }, EVEN],
  ["throw_up_ceiling", { x: 600, y: 300 }, { x: 100, y: -3000 }, EVEN],
  ["throw_straight_up", { x: 600, y: 400 }, { x: 0, y: -2000 }, EVEN],
  ["throw_down", { x: 600, y: 100 }, { x: 300, y: 2000 }, EVEN],
  ["throw_from_floor", { x: 600, y: 585 }, { x: 900, y: -700 }, EVEN],
  ["throw_floor_sideways", { x: 600, y: 585 }, { x: 1500, y: 0 }, EVEN],
  ["throw_short_flight", { x: 600, y: 560 }, { x: 700, y: 300 }, EVEN],
  ["throw_uneven_frames", { x: 300, y: 300 }, { x: 2400, y: -900 }, UNEVEN],
  ["throw_both_walls", { x: 700, y: 200 }, { x: 3100, y: -1500 }, EVEN],
  ["throw_out_of_range", { x: 1300, y: 300 }, { x: 1000, y: -500 }, EVEN],
  ["throw_zero", { x: 300, y: 300 }, { x: 0, y: 0 }, EVEN],
];

const recorded = falls.map(([name, start, velocity, delays]) => ({
  name,
  delays,
  ...run(start, velocity, delays),
}));
recorded.push({ name: "caught_mid_air", delays: EVEN, ...run({ x: 300, y: 25 }, null, EVEN, [{ at: 10, what: "catch" }]) });
recorded.push({ name: "caught_mid_throw", delays: EVEN, ...run({ x: 300, y: 300 }, { x: 1800, y: -600 }, EVEN, [{ at: 12, what: "catch" }]) });
recorded.push({ name: "display_changed", delays: EVEN, ...run({ x: 300, y: 300 }, { x: 1800, y: -600 }, EVEN, [{ at: 8, what: "suspend" }]) });
// A pet wider than the display: no room between the walls.
recorded.push({
  name: "no_room_between_walls",
  delays: EVEN,
  ...run({ x: 0, y: 200 }, { x: 1500, y: -400 }, EVEN, [], { x: 0, y: 25, width: 200, height: 800 }),
});

// Drag samples: [x, y, t], with the release time.
const SAMPLE_SETS = [
  [[[0, 0, 0]], 10],
  [[[0, 0, 0], [10, 0, 16]], 20],
  [[[0, 0, 0], [10, 0, 16]], 200],
  [[[0, 0, 0], [10, 0, 16], [20, 0, 32], [30, 0, 48]], 50],
  [[[0, 0, 0], [5, 2, 10], [30, 10, 20], [80, 25, 30], [140, 40, 40], [150, 42, 60], [151, 42, 90]], 100],
  [[[0, 0, 0], [40, -10, 16], [80, -20, 32], [100, -25, 48], [104, -26, 64], [105, -26, 80]], 90],
  [[[0, 0, 0], [0, 0, 5], [200, 0, 10]], 12],
  [[[0, 0, 0], [300, 300, 200], [310, 300, 216], [400, 300, 232], [600, 280, 248]], 250],
  [[[0, 0, 0], [8, 0, 16], [16, 0, 32]], 40],
  [[[0, 0, 0], [600, 0, 16], [1200, 0, 32], [1800, 0, 48]], 48],
  [[[0, 0, 0], [-90, 120, 20], [-200, 260, 40], [-260, 330, 60]], 70],
  [[[0, 0, 0], [3, 1, 100], [5, 1, 230], [40, 1, 246], [90, 1, 262]], 270],
];
const velocities = SAMPLE_SETS.map(([raw, release]) => {
  const samples = raw.map(([x, y, t]) => ({ x, y, t }));
  return {
    samples: raw,
    release,
    measured: measureReleaseVelocity(samples, release),
    thrown: getThrowVelocity(samples, release),
  };
});

const WALLS = { minX: 0, maxX: 1200, minY: 25 };
const STEPS = [
  [{ x: 100, y: 300, vx: 500, vy: -800 }, 16, WALLS],
  [{ x: 10, y: 300, vx: -1000, vy: 0 }, 16, WALLS],
  [{ x: 1190, y: 300, vx: 2000, vy: 100 }, 16, WALLS],
  [{ x: 600, y: 30, vx: 0, vy: -900 }, 16, WALLS],
  [{ x: 600, y: 300, vx: 0, vy: 2500 }, 16, WALLS],
  [{ x: 600, y: 300, vx: 100, vy: 2300 }, 32, WALLS],
  [{ x: -50, y: 300, vx: 100, vy: 0 }, 16, WALLS],
  [{ x: 600, y: 300, vx: 100, vy: 0 }, 16, { minX: 50, maxX: 50, minY: 25 }],
  [{ x: 600, y: 300, vx: 100, vy: 0 }, -5, WALLS],
];
const steps = STEPS.map(([motion, ms, walls]) => ({ motion, ms, walls, next: advanceThrow(motion, ms, walls) }));

const spins = [[0, -1000], [1000, 0], [700, -700], [-300, 2000], [0, 0]].map(([x, y]) => ({
  velocity: [x, y],
  turn_ms: getSpinTurnMs({ x, y }),
}));
const rotations = [];
for (const direction of [1, -1]) {
  for (const progress of [-0.5, 0, 0.1, 0.25, 0.5, 0.9, 1, 1.5]) {
    rotations.push({ direction, progress, degrees: getSpinRotation(direction, progress) });
  }
}

const target = path.resolve(__dirname, "../crates/core/tests/gravity_cases.json");
const json = JSON.stringify({ work: WORK, size: SIZE, falls: recorded, velocities, steps, spins, rotations }, null, 1);
fs.writeFileSync(target, json + "\n");
console.log(`${recorded.length} falls, ${velocities.length} releases, ${steps.length} steps -> ${target}`);
