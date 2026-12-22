#!/usr/bin/env node
// Draws the diagrams and the chart of the documentation, by day and by night.
//   node tools/docs-art.js
// The colours are those of crates/platform/src/garden.rs. Numbers: docs/comparison-with-original.md.
"use strict";
const fs = require("node:fs");
const path = require("node:path");

const OUT = path.join(__dirname, "..", "docs", "media", "art");
const FONT = "ui-rounded,'SF Pro Rounded','Segoe UI Variable','Segoe UI',system-ui,sans-serif";
const LOOKS = {
  light: { ground: "#fff7f2", panel: "#ffffff", soft: "#fbe6da", ink: "#3d1c18", muted: "#7a5148",
    accent: "#b34a29", on: "#ffffff", line: "#e2b9a4", far: "#fbcda9", near: "#a84f33", other: "#c99a86" },
  dark: { ground: "#1f1519", panel: "#35252b", soft: "#48343a", ink: "#fdeee6", muted: "#d3b6ad",
    accent: "#f5a282", on: "#1f1519", line: "#6b4d50", far: "#4a2a3d", near: "#6e3433", other: "#8a6a6a" },
};
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

function page(c, w, h, title, body, hills = true) {
  const sx = w / 760;
  const land = !hills ? "" : `<g clip-path="url(#r)"><g transform="translate(0 ${h - 62}) scale(${sx} .55)">
<path fill="${c.far}" d="M0 50C120 -10 240 0 360 40S620 0 760 30V140H0z"/><path fill="${c.near}" d="M0 86C160 58 330 68 460 80S680 76 760 66V140H0z"/></g></g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${esc(title)}" font-family="${FONT}">
<title>${esc(title)}</title>
<style>.f{stroke-dasharray:7 7;animation:f 1s linear infinite}@keyframes f{to{stroke-dashoffset:-14}}@media (prefers-reduced-motion:reduce){.f{animation:none}}</style>
<clipPath id="r"><rect width="${w}" height="${h}" rx="24"/></clipPath>
<rect width="${w}" height="${h}" rx="24" fill="${c.ground}"/>${land}
${body}
</svg>
`;
}
const text = (x, y, s, size, fill, o = "") => `<text x="${x}" y="${y}" font-size="${size}" fill="${fill}" ${o}>${esc(s)}</text>`;
const MID = 'text-anchor="middle"';
function box(c, x, y, w, h, title, lines = [], strong = false) {
  const ink = strong ? c.on : c.ink;
  const sub = strong ? c.on : c.muted;
  const top = y + h / 2 - (lines.length * 19) / 2 + 6;
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="16" fill="${strong ? c.accent : c.panel}" stroke="${strong ? c.accent : c.line}" stroke-width="1.5"/>` +
    text(x + w / 2, top, title, 18, ink, `${MID} font-weight="700"`) +
    lines.map((l, i) => text(x + w / 2, top + 21 + i * 19, l, 14, sub, MID)).join("");
}
// A line with a head drawn at its end, so that no marker is needed.
function arrow(c, pts, label, lx, ly, anchor = "middle") {
  const [x1, y1] = pts[pts.length - 2];
  const [x2, y2] = pts[pts.length - 1];
  const a = Math.atan2(y2 - y1, x2 - x1);
  const at = (d, r) => `${(x2 - r * Math.cos(a + d)).toFixed(1)} ${(y2 - r * Math.sin(a + d)).toFixed(1)}`;
  return `<path class="f" d="M${pts.map((p) => p.join(" ")).join("L")}" fill="none" stroke="${c.accent}" stroke-width="2.5"/>` +
    `<path d="M${x2} ${y2}L${at(0.45, 13)}L${at(-0.45, 13)}z" fill="${c.accent}"/>` +
    (label ? text(lx, ly, label, 14, c.muted, `text-anchor="${anchor}"`) : "");
}

const ART = {
  // One measure, so one axis; both bars carry their value.
  memory(c) {
    const w = 960, x = 250, scale = 640 / 200;
    const rows = [
      ["Clawd on Desk 1.8.0", 195, "193–197 MB", c.other, "as in use"],
      ["Clawd Native", 46, "46 MB", c.accent, "as in use"],
    ];
    const axis = [0, 50, 100, 150, 200].map((v) =>
      `<path d="M${x + v * scale} 92V236" stroke="${c.line}" stroke-width="1"${v ? ' stroke-dasharray="2 5"' : ""}/>` +
      text(x + v * scale, 258, `${v}`, 13, c.muted, MID)).join("");
    const bars = rows.map(([name, v, label, fill, note], i) => {
      const y = 112 + i * 62, l = v * scale;
      return text(x - 18, y + 16, name, 17, c.ink, 'text-anchor="end" font-weight="700"') + text(x - 18, y + 34, note, 13, c.muted, 'text-anchor="end"') +
        `<path d="M${x} ${y}h${l - 4}a4 4 0 0 1 4 4v26a4 4 0 0 1-4 4H${x}z" fill="${fill}"/>` +
        (v > 100 ? `<rect x="${x + l - 112}" y="${y + 5}" width="102" height="24" rx="12" fill="${c.panel}"/>` + text(x + l - 61, y + 22, label, 14, c.ink, `${MID} font-weight="700"`)
          : text(x + l + 14, y + 23, label, 18, c.ink, 'font-weight="700"'));
    }).join("");
    return page(c, w, 290, "Memory in use: Clawd on Desk 193 to 197 MB, Clawd Native 46 MB",
      text(40, 46, "Memory in use", 22, c.ink, 'font-weight="800"') + text(40, 70, "MB, both apps side by side on a MacBook Air M1. Shorter is better.", 14, c.muted) + axis + bars, false);
  },

  // From the agent's event to the pet, and the bubble's way back.
  flow(c) {
    return page(c, 1080, 430, "An event goes from the coding agent through a hook to the local server, the core and the pet; answers to permissions go back the same way",
      text(40, 48, "From the agent to the pet", 22, c.ink, 'font-weight="800"') +
      box(c, 40, 90, 180, 96, "AI coding agent", ["Claude Code, Codex…"]) +
      box(c, 300, 90, 180, 96, "Hook", ["ids, state, title", "never your content"]) +
      box(c, 560, 90, 180, 96, "server", ["127.0.0.1", "checks every request"]) +
      box(c, 820, 90, 220, 96, "core", ["what each session does,", "and which one to show"], true) +
      arrow(c, [[220, 138], [298, 138]], "runs", 259, 126) + arrow(c, [[480, 138], [558, 138]], "POST", 519, 126) + arrow(c, [[740, 138], [818, 138]], "event", 779, 126) +
      box(c, 820, 250, 220, 80, "Pet, bubbles, screens", ["drawn by the system"]) +
      arrow(c, [[930, 186], [930, 248]], "effects", 942, 222, "start") +
      box(c, 430, 250, 250, 80, "Your answer", ["bubble, shortcut or channel"]) +
      arrow(c, [[820, 290], [682, 290]], "asks", 751, 278) +
      arrow(c, [[430, 290], [130, 290], [130, 188]], "allow or deny: the first valid answer wins", 146, 278, "start"));
  },

  // Doubt never answers.
  permission(c) {
    const step = (y, title, line) => box(c, 40, y, 430, 70, title, [line]);
    const right = (y, label) => arrow(c, [[470, y], [610, y]], label, 540, y - 11);
    const down = (y) => arrow(c, [[255, y], [255, y + 38]], "no", 267, y + 23, "start");
    return page(c, 970, 540, "How a permission request is decided: Do Not Disturb never answers, automation covers only what you chose, and anything in doubt comes back to you",
      text(40, 48, "Who decides a permission", 22, c.ink, 'font-weight="800"') +
      step(76, "Do Not Disturb, or bubbles off?", "questions and plans still ask when bubbles are off") + right(111, "yes") + box(c, 612, 76, 318, 70, "No answer", ["the agent asks in its own way"]) + down(146) +
      step(186, "Automation off, or not for this tool?", "it comes off") + right(221, "yes") + down(256) +
      step(296, "Destructive, or your review says no?", "two extra checks, if you turned them on") + right(331, "yes") +
      box(c, 612, 186, 318, 180, "The bubble asks you", ["on the desktop, by shortcut,", "in Telegram or in Feishu"], true) + down(366) +
      box(c, 40, 406, 430, 60, "Allowed for you") + arrow(c, [[771, 366], [771, 404]], "you answer", 783, 390, "start") + box(c, 612, 406, 318, 60, "Allow or deny, sent once"), false)
      .replace("</svg>", text(485, 508, "Time ran out, the app closed, a channel failed? Nothing is sent, and the agent asks in its own way.", 15, c.ink, `${MID} font-weight="600"`) + "</svg>");
  },

  // What each crate is for. Only the app knows them all.
  crates(c) {
    const col = (x, title, items) => `<rect x="${x}" y="196" width="232" height="${items.length * 58 + 58}" rx="18" fill="${c.soft}"/>` + text(x + 116, 226, title, 15, c.muted, `${MID} font-weight="700"`) +
      items.map(([n, d], i) => box(c, x + 14, 242 + i * 58, 204, 48, n, [d])).join("");
    return page(c, 1080, 520, "The crates: the desktop app connects input, brain, output and extras",
      text(40, 48, "One app, thirteen crates", 22, c.ink, 'font-weight="800"') +
      box(c, 340, 70, 400, 70, "apps/desktop", ["the program, which connects the others"], true) +
      [156, 412, 668, 924].map((x) => arrow(c, [[540, 140], [540, 166], [x, 166], [x, 194]])).join("") +
      col(40, "Hears", [["server", "local HTTP"], ["agents", "29 tools, their hooks"], ["remote", "SSH tunnels"]]) +
      col(296, "Decides", [["core", "pure: no I/O at all"], ["settings", "the only writer"], ["doctor", "what is wrong, and why"]]) +
      col(552, "Shows", [["platform", "AppKit and Win32"], ["ui", "what each screen says"], ["theme · anim", "drawings into frames"]]) +
      col(808, "Reaches out", [["channels", "phone and chat"], ["extras", "quotas, footprints…"], ["updates", "signed versions"]]));
  },

  // The four falling-asleep steps, and what wakes it.
  sleep(c) {
    const s = [["idle", "you move the mouse"], ["looks around", "after 20 s"], ["yawns", "after 60 s"], ["dozes", "3 s later"], ["deep sleep", "after 10 min"]];
    return page(c, 1080, 250, "The pet falls asleep in steps: it looks around after 20 seconds, yawns after 60, dozes, and sleeps deeply after 10 minutes; anything wakes it",
      text(40, 48, "Falling asleep", 22, c.ink, 'font-weight="800"') + s.map(([a, b], i) => box(c, 40 + i * 206, 80, 176, 74, a, [b], i === 4) + (i < 4 ? arrow(c, [[216 + i * 206, 117], [244 + i * 206, 117]]) : "")).join(""));
  },
};

fs.mkdirSync(OUT, { recursive: true });
for (const [look, colours] of Object.entries(LOOKS)) {
  for (const [name, draw] of Object.entries(ART)) fs.writeFileSync(path.join(OUT, `${name}-${look}.svg`), draw(colours));
}
