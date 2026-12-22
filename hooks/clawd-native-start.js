#!/usr/bin/env node
// Opens the pet when a session of Claude Code or Codex starts, if the owner asked for that and it
// is not open yet. Usage: node clawd-native-start.js <the app's program>
//
// Prints nothing and always succeeds, so it cannot change what the agent does.
//
// Adapted from hooks/auto-start.js of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const { spawn } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
/** Sessions that start together open one pet: how long the first has to get it running. */
const STARTING_MS = 15_000;

function isRunning(folder) {
  try {
    const { app, ownerPid } = JSON.parse(fs.readFileSync(path.join(folder, "runtime.json"), "utf8"));
    if (app !== APP || !Number.isInteger(ownerPid) || ownerPid < 2) return false;
    process.kill(ownerPid, 0);
    return true;
  } catch (error) {
    // It runs, as someone else.
    return error.code === "EPERM";
  }
}

/** Whether this session is the one that opens it. */
function claim(folder) {
  const file = path.join(folder, "starting");
  try {
    if (Date.now() - fs.statSync(file).mtimeMs < STARTING_MS) return false;
    fs.unlinkSync(file);
  } catch {}
  try {
    fs.closeSync(fs.openSync(file, "wx"));
    return true;
  } catch {
    return false;
  }
}

function open(program) {
  const folder = path.join(os.homedir(), ".clawd-native");
  if (!program || !path.isAbsolute(program) || !fs.existsSync(program)) return;
  if (isRunning(folder) || !claim(folder)) return;
  const child = spawn(program, [], { cwd: os.homedir(), detached: true, stdio: "ignore" });
  child.on("error", () => {});
  child.unref();
}

/** For Codex, whose hook is one for everything: the app leaves its program here if it may. */
function openForCodex() {
  try {
    open(fs.readFileSync(path.join(os.homedir(), ".clawd-native", "codex-start"), "utf8").trim());
  } catch {}
}

if (require.main === module) {
  try {
    open(process.argv[2]);
  } catch {}
}

module.exports = { openForCodex };
