// Records the original's pet size for a share of the display, for crates/platform/tests/size.rs.
// Usage: node tools/record-size.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { getProportionalPixelSize } = require(path.join(upstream, "src/size-utils.js"));

const AREAS = [
  { x: 0, y: 25, width: 1440, height: 875 },
  { x: 0, y: 0, width: 2560, height: 1415 },
  { x: 1440, y: 0, width: 1080, height: 1895 },
  { x: 0, y: 0, width: 800, height: 1280 },
  { x: 0, y: 0, width: 600, height: 2000 },
  { x: 0, y: 0, width: 1512, height: 944 },
  { x: 0, y: 0, width: 1000, height: 1000 },
  { x: 0, y: 0, width: 3008, height: 1667 },
];
const RATIOS = [6, 9, 12, 15, 18, 0.5, 30, 33.3, 9.5];

const cases = [];
for (const area of AREAS) {
  for (const ratio of RATIOS) {
    cases.push({ area, ratio, side: getProportionalPixelSize(ratio, area).width });
  }
}
cases.push({ area: AREAS[0], ratio: null, side: getProportionalPixelSize(NaN, AREAS[0]).width });

const target = path.resolve(__dirname, "../crates/platform/tests/size_cases.json");
fs.writeFileSync(target, JSON.stringify(cases, null, 1) + "\n");
console.log(`${cases.length} sizes -> ${target}`);
