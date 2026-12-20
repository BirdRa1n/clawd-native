#!/usr/bin/env node
// Records how the original checks and fills in invented themes, and what it shows with them.
// Usage: node tools/record-themes.cjs <path to clawd-on-desk>
"use strict";

const fs = require("node:fs");
const path = require("node:path");

const box = (x, y, width, height) => ({ x, y, width, height });
const base = (changes = {}) => ({
  schemaVersion: 1,
  name: "Test",
  version: "1.0.0",
  viewBox: box(0, 0, 64, 64),
  states: {
    idle: ["idle.svg"],
    working: ["working.svg"],
    thinking: ["thinking.svg"],
    sleeping: ["sleeping.svg"],
  },
  sleepSequence: { mode: "direct" },
  ...changes,
});
const states = (more, changes = {}) => base({ ...changes, states: { ...base().states, ...more } });

const CASES = {
  smallest_valid: base(),
  missing_everything: {},
  wrong_schema_version: base({ schemaVersion: "1" }),
  missing_required_state: states({ thinking: [], working: undefined }),
  states_as_objects: states({ error: { files: ["a.svg"] }, carrying: { files: [], fallbackTo: "error" }, _comment: "x" }),
  fallback_chain: states({ sweeping: { fallbackTo: "carrying" }, carrying: { fallbackTo: "error" }, error: { fallbackTo: "working" } }),
  fallback_cycle: states({ error: { fallbackTo: "attention" }, attention: { fallbackTo: "error" } }),
  fallback_too_long: states({
    error: { fallbackTo: "attention" }, attention: { fallbackTo: "notification" },
    notification: { fallbackTo: "sweeping" }, sweeping: { fallbackTo: "carrying" }, carrying: ["c.svg"],
  }),
  fallback_to_nothing: states({ error: { fallbackTo: "nowhere" } }),
  fallback_not_allowed: states({ juggling: { fallbackTo: "working" } }),
  full_sleep_incomplete: base({ sleepSequence: { mode: "full" } }),
  full_sleep: states(
    { yawning: ["y.svg"], dozing: ["d.svg"], collapsing: ["c.svg"], waking: ["w.svg"] },
    { sleepSequence: undefined, timings: { yawnDuration: 2000, collapseDuration: 800, mouseSleepTimeout: 30000, dndSkipYawn: true } },
  ),
  direct_sleep: states({ waking: ["w.svg"] }),
  bad_sleep_mode: base({ sleepSequence: { mode: "deep" } }),
  eyes_on_a_gif: states({ idle: ["idle.gif"] }, { eyeTracking: { enabled: true, states: ["idle"] } }),
  eyes_without_states: base({ eyeTracking: { enabled: true } }),
  eyes: base({ eyeTracking: { enabled: true, states: ["idle"], eyeRatioX: 0.4, maxOffset: 2 } }),
  tiers_out_of_order: states({ juggling: ["j.svg"] }, {
    workingTiers: [{ minSessions: 1, file: "one.svg" }, { minSessions: 4, files: ["four.svg", "five.svg"], file: "old.svg" }, { minSessions: 2, file: "two.svg" }],
    jugglingTiers: [{ minSessions: 2, file: "many.svg" }],
  }),
  empty_tier: base({ workingTiers: [{ minSessions: 1, files: [] }, { minSessions: 2, files: ["a.svg", ""] }] }),
  several_drawings: states({ thinking: ["a.svg", "b.svg"], executing: ["run.svg"] }),
  paths_in_file_names: states({ idle: ["../../etc/idle.svg"], error: ["C:\\art\\error.svg"] }, {
    workingTiers: [{ minSessions: 1, file: "/tmp/one.svg" }],
    sleepingHitboxFiles: ["../sleeping.svg"],
    fileHitBoxes: { "a/working.svg": { x: 1, y: 2, w: 3, h: 4 }, "bad.svg": { x: 1 }, "flat.svg": { x: 0, y: 0, w: 0, h: 1 } },
    fileViewBoxes: { "b/thinking.svg": box(1, 2, 3, 4), "bad.svg": box(0, 0, -1, 1) },
  }),
  layout_without_box: base({ layout: { centerX: 3 } }),
  layout: base({ layout: { contentBox: box(12, 10, 40, 48), visibleHeightRatio: 0.4 } }),
  layout_complete: base({
    viewBox: box(-15, -25, 45, 45),
    layout: { contentBox: box(-4, -3, 23, 20), centerX: 7.5, baselineY: 17, centerXRatio: 0.45, visibleHeightRatio: 0.58, baselineBottomRatio: 0.1 },
    objectScale: { fileScales: { "working.svg": 1.2 }, fileOffsets: { "thinking.svg": { x: 3, y: -4 } } },
    hitBoxes: { default: { x: -1, y: 5, w: 17, h: 12 }, wide: { x: -3, y: 3, w: 21, h: 14 } },
    wideHitboxFiles: ["working.svg"],
    sleepingHitboxFiles: ["sleeping.svg"],
    fileViewBoxes: { "sleeping.svg": box(-20, -25, 60, 45) },
  }),
  wide_canvas: base({ viewBox: box(0, 0, 200, 50), layout: { contentBox: box(80, 5, 40, 40) } }),
  object_scale: base({
    viewBox: box(-10, 0, 100, 80),
    eyeTracking: { enabled: true, states: ["idle"] },
    objectScale: { fileScales: { "working.svg": 0.5 }, fileOffsets: { "idle.svg": { x: 5, y: 6 } } },
  }),
  object_scale_explicit: base({ objectScale: { widthRatio: 1, heightRatio: 1, offsetX: 0, offsetY: 0, imgWidthRatio: 0.9, imgOffsetX: 0.05, objBottom: 0.1, imgBottom: 0.2 } }),
  several_idle: states({ idle: ["rest.svg", "other.svg"], notification: { fallbackTo: "idle" } }),
  tiers_from_three: states({ juggling: ["j.svg"] }, {
    workingTiers: [{ minSessions: 3, file: "three.svg" }], jugglingTiers: [{ minSessions: 2.5, file: "many.svg" }],
  }),
  eyes_without_layout: base({ viewBox: box(0, 0, 80, 40), eyeTracking: { enabled: true, states: ["working"] } }),
  document_files: base({ viewBox: box(0, 0, 80, 40), rendering: { objectChannelFiles: ["thinking.svg"] } }),
  all_documents: states({ working: ["working.gif"] }, { viewBox: box(0, 0, 80, 40), rendering: { svgChannel: "object" } }),
  mini_file_name: states({ error: ["mini-error.svg"], attention: ["mini-root.svg"] }, {
    layout: { contentBox: box(12, 10, 40, 48) }, fileViewBoxes: { "mini-root.svg": box(0, 0, 64, 64) },
  }),
  reactions: states({ dizzy: ["dizzy.svg"] }, {
    reactions: {
      _comment: "x", drag: { file: "drag.svg", fileLeft: "a/left.svg", fileRight: "right.svg" },
      clickLeft: { file: "poke-left.svg", duration: 2000 }, clickRight: { file: "poke-right.svg" },
      annoyed: { file: "annoyed.svg", duration: 0 }, double: { files: ["jump.svg", "../spin.svg"], file: "old.svg", duration: 3000 },
    },
    timings: { mouseIdleTimeout: 9000, autoReturn: { dizzy: 4000 } },
    eyeTracking: { enabled: true, states: ["idle"], shadowStretch: 0.2, shadowShift: 0.5 },
    idleAnimations: [{ _comment: "x", file: "art/look.svg", duration: 6500 }, { file: "nap.svg", duration: 1000, mirrorOnRightSide: true }],
    transitions: { "working.svg": { in: 150, out: 80 }, "idle.svg": { in: 100 } },
    displayHintMap: { design: "x/designing.svg", read: "reading.svg" },
    completionVisualMap: { design: "hearts.svg" },
    sounds: { complete: "../done.mp3" },
  }),
  bad_completion_visuals: base({ displayHintMap: { a: "a.svg" }, completionVisualMap: { a: "../a.svg", b: "b.svg" } }),
  completion_visuals_as_list: base({ completionVisualMap: [] }),
  bad_mirroring: base({ idleAnimations: [{ file: "a.svg", duration: 1, mirrorOnRightSide: "yes" }] }),
  missing_canvas_side: base({ viewBox: { x: 0, y: 0, width: 64 } }),
  mini_complete: base({ miniMode: {
    offsetRatio: 0.4,
    states: {
      "mini-idle": ["m-idle.svg"], "mini-enter": ["m-enter.svg"], "mini-enter-sleep": ["m-enter-sleep.svg"],
      "mini-crabwalk": ["m-walk.svg"], "mini-peek": ["m-peek.svg"], "mini-alert": ["m-alert.svg"],
      "mini-happy": ["m-happy.svg"], "mini-sleep": ["m-sleep.svg"], "mini-working": ["m-work.svg"],
      "mini-peek-hold": ["m-hold.svg"], "mini-sleep-peek": ["m-sleep-peek.svg"],
    },
    peek: { offsetRatio: 0.2, delayMs: 150, durationMs: 300 },
    sleepPeek: { delayMs: 600 },
    timings: { minDisplay: { "mini-alert": 3000 }, autoReturn: { "mini-alert": 3000, "mini-happy": 2000 } },
  } }),
  mirror_fields: base({
    states: { idle: ["idle.svg"], roam: ["walk.svg"], working: ["work.svg"], thinking: ["t.svg"], sleeping: ["s.svg"] },
    idleAnimations: [
      { file: "look.svg", duration: 3000 },
      { file: "bubble.svg", duration: 4000, mirrorOnRightSide: true },
      { file: "idle.svg", duration: 2000, mirrorOnRightSide: true },
      { file: "sign.svg", duration: 2000, mirrorOnRightSide: true },
    ],
    mirroredFiles: { "sign.svg": "sign-left.svg", "dir/m-happy.svg": "m-happy-left.svg" },
    roamFlipAssets: true,
    miniMode: { flipAssets: true, glyphFlips: { z: 4, "z-small": 3, bad: "x" }, states: {
      "mini-idle": ["m-idle.svg"], "mini-enter": ["m-enter.svg"], "mini-enter-sleep": ["m-enter.svg"],
      "mini-crabwalk": ["m-walk.svg"], "mini-peek": ["m-peek.svg"], "mini-alert": ["m-alert.svg"],
      "mini-happy": ["m-happy.svg"], "mini-sleep": ["m-sleep.svg"],
    } },
  }),
  mirror_roam_from_idle: base({
    states: { idle: ["idle.svg"], roam: ["idle.svg"], working: ["w.svg"], thinking: ["t.svg"], sleeping: ["s.svg"] },
  }),
  mirror_bad: base({
    roamFlipAssets: "yes",
    idleAnimations: [{ file: "a.svg", duration: 1000, mirrorOnRightSide: 1 }],
    mirroredFiles: { "a.svg": 3, "b.svg": "dir/b.svg", "c.svg": "", "d.svg": "e.svg" },
  }),
  mirror_files_not_object: base({ mirroredFiles: ["a.svg"] }),
  mini_defaults: base({ miniMode: { states: {
    "mini-idle": ["a.svg"], "mini-enter": ["a.svg"], "mini-enter-sleep": ["a.svg"], "mini-crabwalk": ["a.svg"],
    "mini-peek": ["a.svg"], "mini-alert": ["a.svg"], "mini-happy": ["a.svg"], "mini-sleep": ["a.svg"],
  } } }),
  mini_missing_states: base({ miniMode: { states: { "mini-idle": ["a.svg"], "mini-peek": [], "mini-peek-hold": [] } } }),
  mini_bad_peek: base({ miniMode: { states: {
    "mini-idle": ["a.svg"], "mini-enter": ["a.svg"], "mini-enter-sleep": ["a.svg"], "mini-crabwalk": ["a.svg"],
    "mini-peek": ["a.svg"], "mini-alert": ["a.svg"], "mini-happy": ["a.svg"], "mini-sleep": ["a.svg"],
  }, peek: { offsetRatio: 0.9, delayMs: 100, durationMs: "x" }, sleepPeek: "slow" } }),
  mini_empty_peek_state: base({ miniMode: { states: {
    "mini-idle": ["a.svg"], "mini-enter": ["a.svg"], "mini-enter-sleep": ["a.svg"], "mini-crabwalk": ["a.svg"],
    "mini-peek": ["a.svg"], "mini-alert": ["a.svg"], "mini-happy": ["a.svg"], "mini-sleep": ["a.svg"],
    "mini-sleep-peek": ["b.svg", ""],
  } } }),
  mini_unsupported: base({ miniMode: { supported: false, states: { "mini-idle": ["a.svg"] } } }),
};

const SIDE = 240;
const list = (b) => b && [b.x, b.y, b.width, b.height];
const hit = (b) => b && [b.x, b.y, b.w, b.h];
const map = (object, change) => Object.fromEntries(Object.entries(object).map(([k, v]) => [k, change(v)]));

/** The filled-in values this project uses. */
function describe(theme, tierFiles) {
  const tiers = (group) => (group || []).map((tier) => ({ from: tier.minSessions, files: tierFiles(tier) }));
  const t = theme.timings;
  const e = theme.eyeTracking;
  const o = theme.objectScale;
  const l = theme.layout;
  return {
    name: theme.name,
    viewBox: list(theme.viewBox),
    states: map(theme._stateBindings, ({ files, fallbackTo }) => ({ files, fallbackTo })),
    workingTiers: tiers(theme.workingTiers),
    jugglingTiers: tiers(theme.jugglingTiers),
    directSleep: theme.sleepSequence.mode === "direct",
    timings: {
      minDisplay: t.minDisplay, autoReturn: t.autoReturn, yawnDuration: t.yawnDuration,
      wakeDuration: t.wakeDuration, deepSleepTimeout: t.deepSleepTimeout,
      mouseSleepTimeout: t.mouseSleepTimeout, mouseIdleTimeout: t.mouseIdleTimeout, collapseDuration: t.collapseDuration || 0,
      dndSkipYawn: !!t.dndSkipYawn,
    },
    layout: l && {
      contentBox: list(l.contentBox), centerX: l.centerX, baselineY: l.baselineY, centerXRatio: l.centerXRatio,
      visibleHeightRatio: l.visibleHeightRatio, baselineBottomRatio: l.baselineBottomRatio,
    },
    objectScale: {
      widthRatio: o.widthRatio, heightRatio: o.heightRatio, offsetX: o.offsetX,
      objBottom: o.objBottom ?? 1 - o.offsetY - o.heightRatio,
      imgWidthRatio: o.imgWidthRatio, imgOffsetX: o.imgOffsetX, imgBottom: o.imgBottom,
      fileScales: o.fileScales || {}, fileOffsets: map(o.fileOffsets || {}, (p) => [p.x || 0, p.y || 0]),
    },
    hitBoxes: map(theme.hitBoxes, hit),
    fileHitBoxes: map(theme.fileHitBoxes, hit),
    fileViewBoxes: map(theme.fileViewBoxes, list),
    wideHitboxFiles: theme.wideHitboxFiles,
    sleepingHitboxFiles: theme.sleepingHitboxFiles,
    eyeTracking: {
      enabled: !!e.enabled, states: e.states, eyeRatioX: e.eyeRatioX, eyeRatioY: e.eyeRatioY,
      maxOffset: e.maxOffset, bodyScale: e.bodyScale,
      // Filled in by the renderer.
      shadowStretch: e.shadowStretch || 0.15, shadowShift: e.shadowShift || 0.3,
    },
    reactions: Object.fromEntries(Object.entries(theme.reactions || {}).filter(([, r]) => typeof r === "object").map(([name, r]) => [name, {
      files: r.files || (r.file ? [r.file] : []), left: r.fileLeft || null, right: r.fileRight || null, duration: r.duration || null,
    }])),
    idleAnimations: theme.idleAnimations.map(({ file, duration, mirrorOnRightSide }) => ({
      file, duration, mirrorOnRightSide: mirrorOnRightSide === true,
    })),
    mirroredFiles: theme.mirroredFiles,
    roamFlipAssets: theme.roamFlipAssets,
    transitions: map(theme.transitions || {}, (fade) => [fade.in || 0, fade.out || 0]),
    displayHintMap: theme.displayHintMap,
    completionVisualMap: theme.completionVisualMap,
    sounds: theme.sounds,
    miniMode: describeMini(theme.miniMode),
  };
}

/** As `mini.js` reads it: `null` without mini mode, and the peeks as `getPeekMotion` fills them in. */
function describeMini(mini) {
  if (!mini || mini.supported === false) return null;
  const motion = (own, under = {}) => ({
    offsetRatio: own.offsetRatio ?? under.offsetRatio ?? null,
    delayMs: own.delayMs ?? under.delayMs ?? 0,
    durationMs: own.durationMs ?? under.durationMs ?? 200,
  });
  const awake = mini.peek || {};
  return {
    offsetRatio: mini.offsetRatio,
    states: mini.states || {},
    peek: motion(awake),
    sleepPeek: motion(mini.sleepPeek || {}, awake),
    flipAssets: !!mini.flipAssets,
    // The renderer writes each width into a transform; only numbers draw anything.
    glyphFlips: Object.fromEntries(Object.entries(mini.glyphFlips || {}).filter(([, w]) => Number.isFinite(w))),
  };
}

function main() {
  const source = process.argv[2] && path.resolve(process.argv[2]);
  if (!source) throw new Error("usage: node tools/record-themes.cjs <path to clawd-on-desk>");
  const load = (name) => require(path.join(source, "src", name));
  const schema = load("theme-schema");
  const visuals = load("state-visual-resolver");
  const hitboxes = load("state-hitbox-resolver");
  const geometry = load("hit-geometry");
  const out = path.join(__dirname, "..", "crates", "theme", "tests", "cases");
  fs.mkdirSync(out, { recursive: true });
  console.warn = () => {};
  for (const [name, raw] of Object.entries(CASES)) {
    const theme = JSON.parse(JSON.stringify(raw));
    const errors = schema.validateTheme(theme);
    const result = { theme: raw, errors };
    if (errors.length === 0) {
      const full = schema.mergeDefaults(theme, name, false);
      result.filled = describe(full, schema.getTierFiles);
      result.shown = show(full, { visuals, hitboxes, geometry });
      if (name.startsWith("mirror") || name === "mini_complete") {
        result.mirrored = mirrored(full, load("mirrored-files"));
      }
    }
    fs.writeFileSync(path.join(out, `${name}.json`), `${JSON.stringify(result, null, 1)}\n`);
    console.log(name.padEnd(24), errors.length ? errors.join(" | ") : "ok");
  }
}

/** Whether the drawing is mirrored, and which file is shown, in every situation that matters. */
function mirrored(theme, { isVisualMirrored, resolveMirroredFile }) {
  const idle = theme.idleAnimations.map((a) => a.file);
  const mini = (state) => ((theme.miniMode && theme.miniMode.states) || {})[state] || [];
  const files = {
    idle: [theme.states.idle[0], ...idle],
    roam: (theme.states.roam && theme.states.roam.files) || theme.states.roam || [],
    working: [(theme.states.working || [])[0]].filter(Boolean),
    "mini-idle": mini("mini-idle"),
    "mini-crabwalk": mini("mini-crabwalk"),
    "mini-happy": mini("mini-happy"),
  };
  const entries = [];
  for (const [state, list] of Object.entries(files)) {
    for (const file of [...new Set(list)]) {
      for (const miniMode of [false, true]) {
        for (const miniEdge of ["left", "right"]) {
          for (const roamHeadingLeft of [false, true]) {
            for (const petOnRightSide of [false, true]) {
              const context = { miniMode, miniEdge, roamHeadingLeft, file, petOnRightSide };
              const flip = isVisualMirrored(theme, state, context);
              entries.push({ state, ...context, mirrored: flip, shows: resolveMirroredFile(theme, file, flip) });
            }
          }
        }
      }
    }
  }
  return entries;
}

/** For each state and count: the candidates, and where the first one and its click area go. */
function show(theme, { visuals, hitboxes, geometry }) {
  const bindings = visuals.buildStateBindings(theme);
  const runtime = hitboxes.createHitboxRuntime(theme);
  const bounds = { x: 0, y: 0, width: SIDE, height: SIDE };
  const all = ["idle", "thinking", "working", "executing", "juggling", "attention", "error", "notification",
    "sweeping", "carrying", "yawning", "dozing", "collapsing", "sleeping", "waking"];
  const entries = [];
  for (const state of all) {
    const tiered = { working: theme.workingTiers, executing: theme.workingTiers, juggling: theme.jugglingTiers }[state];
    for (const count of tiered ? [1, 2, 3, 5] : [1]) {
      // `pick` sees every candidate; one is drawn at random in the app.
      let files = [];
      const pick = (found) => { files = found; return found[0] || null; };
      const options = { theme, stateSvgs: theme.states, pickVisualFile: (_, found) => pick(found) };
      const busy = new Map(Array.from({ length: count }, (_, i) => [i, { state: state === "juggling" ? "juggling" : "working" }]));
      let file = visuals.getSvgOverride(state, { ...options, sessions: busy, displayHintMap: {}, idleFollowSvg: theme.states.idle[0] });
      if (state === "idle") files = [file];
      if (!file) file = visuals.resolveVisualBinding(state, bindings, { pickStateFile: pick });
      const art = geometry.getAssetRectScreen(theme, bounds, state, file);
      const click = geometry.getHitRectScreen(theme, bounds, state, file, hitboxes.resolveHitBoxForSvg(file, runtime));
      entries.push({
        state, count, files: [...files],
        canvas: [art.x, art.y, art.w, art.h],
        hit: [click.left, click.top, click.right - click.left, click.bottom - click.top],
      });
    }
  }
  return entries;
}

main();
