// Records how the original reads `roam-area.json` and maps a picked rectangle to fractions,
// for crates/core/tests/fence.rs.
// Usage: node tools/record-fence.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const TEXTS = [
  '{"enabled": true, "left": 0.25, "top": 0.1, "right": 0.75, "bottom": 0.9}',
  '{"enabled": true, "left": 0.3}',
  '{"enabled": true}',
  '{"enabled": false}',
  '{"enabled": false, "left": 0.9, "right": 0.1}',
  '{"enabled": false, "left": "0.2"}',
  '\ufeff{"enabled": true, "left": 0.2}',
  '\ufeff\ufeff{"enabled": true}',
  '{"enabled": "true"}',
  '{"enabled": 1}',
  '{"left": 0.2}',
  '{"enabled": true, "left": "0.2"}',
  '{"enabled": true, "left": null}',
  '{"enabled": true, "left": 0.5, "right": 0.5}',
  '{"enabled": true, "left": 0.6, "right": 0.5}',
  '{"enabled": true, "top": -0.1}',
  '{"enabled": true, "bottom": 1.0000001}',
  '{"enabled": true, "right": 1e400}',
  '{"enabled": true, "left": 0, "top": 0, "right": 1, "bottom": 1}',
  '{"enabled": true, "left": 1e-7, "extra": [1, 2]}',
  '{"enabled": true, "left": 0.2,',
  "",
  "null",
  "[]",
  '"enabled"',
  "true",
  '{"enabled": true} {"enabled": false}',
  '  {"enabled": true, "left": 0.1}  \n',
  '{"enabled": true, "left": 0.1, "left": 0.4}',
  '{"enabled": true, "top": true}',
];

const AREA = { width: 1440, height: 875 };
const SELECTIONS = [
  [{ x: 360, y: 100, width: 720, height: 600 }, { width: 240, height: 240 }],
  [{ x: 0, y: 0, width: 1440, height: 875 }, { width: 240, height: 240 }],
  [{ x: 100.4, y: 50.6, width: 300.5, height: 240.2 }, { width: 240, height: 240 }],
  [{ x: 100, y: 100, width: 239, height: 300 }, { width: 240, height: 240 }],
  [{ x: 100, y: 100, width: 300, height: 239.4 }, { width: 240, height: 240 }],
  [{ x: 1300, y: 100, width: 241, height: 300 }, { width: 240, height: 240 }],
  [{ x: -1, y: 100, width: 300, height: 300 }, { width: 240, height: 240 }],
  [{ x: 1, y: 2, width: 1437, height: 871 }, { width: 240, height: 240 }],
  [{ x: 333, y: 333, width: 333, height: 333 }, { width: 240.2, height: 240 }],
];

function main() {
  const source = process.argv[2] && path.resolve(process.argv[2]);
  if (!source) throw new Error("usage: node tools/record-fence.cjs <path to clawd-on-desk>");
  const { parseFence } = require(path.join(source, "src", "roam-fence"));
  const picker = require(path.join(source, "src", "roam-fence-picker"));
  const settings = require(path.join(source, "src", "roam-fence-settings"));
  const toFence = picker.selectionToFence || picker.__test?.selectionToFence;
  if (!toFence) throw new Error("selectionToFence is not exported");
  const normalize = settings.normalizeFence || settings.__test?.normalizeFence;
  const parsed = TEXTS.map((text) => ({ text, fence: parseFence(text) }));
  const picked = SELECTIONS.map(([selection, minimum]) => {
    const fence = toFence(selection, AREA, minimum);
    return { selection, minimum, fence, saved: fence && normalize ? normalize(fence) : null };
  });
  const geometry = require(path.join(source, "src", "roam-fence-picker-geometry"));
  const selection = { x: 200, y: 150, width: 400, height: 300 };
  const tiny = { x: 0, y: 100, width: 1, height: 200 };
  const hits = [];
  for (const rect of [selection, tiny, null]) {
    for (const x of [-20, 0, 1, 5, 187, 188, 200, 212, 213, 350, 588, 600, 612, 613]) {
      for (const y of [99, 100, 137, 138, 150, 162, 250, 300, 438, 450, 462, 463]) {
        hits.push({ selection: rect, point: { x, y }, mode: geometry.hitTestSelection(rect, { x, y }) });
      }
    }
  }
  const area = { width: 1000, height: 800 };
  const updates = [];
  const modes = ["draw", "move", "n", "s", "e", "w", "ne", "nw", "se", "sw"];
  const moves = [[350, 250, 500, 400], [350, 250, 1000, 800], [200, 250, 100, 250], [600, 450, 1200, 900],
    [200, 150, 700, 600], [800, 700, 300, 200], [1000, 800, 1000, 800], [10.4, 20.6, -50, 900.2], [0, 0, 0, 0]];
  for (const mode of modes) {
    for (const initial of [selection, tiny, null]) {
      for (const [sx, sy, cx, cy] of moves) {
        const start = { x: sx, y: sy };
        const current = { x: cx, y: cy };
        updates.push({ mode, start, current, initial, result: geometry.updateSelection(mode, start, current, initial, area) });
      }
    }
  }
  const out = path.join(__dirname, "..", "crates", "core", "tests", "fence_cases.json");
  fs.writeFileSync(out, `${JSON.stringify({ area: AREA, parsed, picked, pickerArea: area, hits, updates }, null, 1)}\n`);
  console.log(`${parsed.length} texts, ${picked.length} selections`);
}

main();
