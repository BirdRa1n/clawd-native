// Records the original's agent registry (agents/registry.js) as the table crates/agents reads:
// ids, names, macOS process names, event maps and capabilities, in the original's order.
// Usage: node tools/record-agents.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { getAllAgents } = require(path.join(upstream, "agents/registry.js"));

const agents = getAllAgents().map((agent) => ({
  id: agent.id,
  name: agent.name,
  category: agent.category || null,
  process_names: (agent.processNames && agent.processNames.mac) || [],
  recovery_process_names: (agent.startupRecoveryProcessNames && agent.startupRecoveryProcessNames.mac) || [],
  event_source: agent.eventSource,
  config_format: (agent.hookConfig && agent.hookConfig.configFormat) || null,
  event_map: agent.eventMap || {},
  log_event_map: agent.logEventMap || {},
  capabilities: agent.capabilities || {},
}));

const target = path.join(__dirname, "../crates/agents/src/registry.json");
fs.writeFileSync(target, JSON.stringify({ upstream: "agents/registry.js", agents }, null, 2) + "\n");
console.log(`${agents.length} agents -> ${path.relative(process.cwd(), target)}`);
