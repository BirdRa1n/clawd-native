#!/usr/bin/env node
// Writes the app's two sounds. Usage: node tools/make-sounds.cjs
//
// Made for this project, AGPL-3.0-only. Soft bells: a tone with two quiet overtones that fade out.
"use strict";

const fs = require("node:fs");
const path = require("node:path");

const RATE = 22_050;
const LOUDNESS = 0.3;
const C6 = 1046.5, E6 = 1318.5, G6 = 1568, A5 = 880;

// Each note: start in seconds, frequency in hertz, how fast it fades.
const SOUNDS = {
  complete: { seconds: 0.75, notes: [[0, C6, 9], [0.09, E6, 9], [0.18, G6, 6]] },
  confirm: { seconds: 0.6, notes: [[0, E6, 12], [0.14, A5, 8]] },
};

function bell(time, frequency, fade) {
  if (time < 0) return 0;
  const tone = [[1, 1], [2, 0.25], [3.01, 0.08]]
    .reduce((sum, [times, part]) => sum + part * Math.sin(2 * Math.PI * frequency * times * time) * Math.exp(-fade * times * time), 0);
  // Starts without a click.
  return tone * Math.min(time / 0.004, 1);
}

for (const [name, { seconds, notes }] of Object.entries(SOUNDS)) {
  const count = Math.round(seconds * RATE);
  const data = Buffer.alloc(count * 2);
  for (let i = 0; i < count; i++) {
    const time = i / RATE;
    const sum = notes.reduce((total, [start, ...note]) => total + bell(time - start, ...note), 0);
    const end = Math.min((seconds - time) / 0.05, 1);
    data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, (sum * end * LOUDNESS) / 1.5)) * 32_767), i * 2);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(RATE, 24);
  header.writeUInt32LE(RATE * 2, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  fs.writeFileSync(path.join(__dirname, "..", "assets", "sounds", `${name}.wav`), Buffer.concat([header, data]));
}
