// Records the original's permission automation for Claude Code, for crates/core/tests/automation.rs.
// Usage: node tools/record-automation.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const policy = require(path.join(upstream, "src/permission-automation-policy.js"));

const TOOLS = [
  "Bash", "bash", "Edit", "Write", "Read", "Glob", "Grep", "WebFetch", "WebSearch", "Task", "Agent",
  "TodoWrite", "NotebookEdit", "BashOutput", "KillShell", "Skill", "SlashCommand", "ListMcpResourcesTool",
  "ReadMcpResourceTool", "EnterPlanMode", "PowerShell", "Monitor", "CronCreate", "ToolSearch", "SendMessage",
  "TaskCreate", "TaskUpdate", "WaitForMcpServers", "Workflow",
  "AskUserQuestion", "askuserquestion", "AskUserQuestionTool", "ask_user_question",
  "ExitPlanMode", "ExitPlanModeTool", "exitplanmode",
  "mcp__github__create_issue", "mcp__a__b__c", "mcp__github", "mcp____x", "MCP__Server__Tool", "mcp__s__",
  "Unknown", "unknown", "", "  Bash  ", "SomeNewTool", "Clarify",
];
const MODES = ["off", "auto-tools", "unattended", "bogus"];
const classify = (toolName) => policy.classifyPermissionInteraction({ agentId: "claude-code", eventKind: "permission", toolName });
const tools = TOOLS.map((tool) => {
  const interaction = classify(tool);
  return {
    tool,
    intent: interaction.intent,
    auto_tools: interaction.automationEligibility.autoTools,
    unattended: interaction.automationEligibility.unattended,
    allow_deny: interaction.capabilities.allowDeny,
    answer_questions: interaction.capabilities.answerQuestions,
    actions: Object.fromEntries(MODES.flatMap((mode) => [false, true].map((hold) => [
      `${mode}${hold ? "+hold" : ""}`,
      policy.evaluatePermissionAutomation({ mode, interaction, reminderHold: hold }),
    ]))),
  };
});

const target = path.resolve(__dirname, "../crates/core/tests/automation_cases.json");
fs.writeFileSync(target, JSON.stringify({ tools, auto_answer: "You choose whatever is best." }, null, 1) + "\n");
console.log(`${tools.length} tools`);
