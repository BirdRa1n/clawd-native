# AI coding tools

<p align="center"><img src="../media/pet/subagent-2.png" width="170" alt="Clawd juggling"></p>

The pet can follow **29 coding tools**. Connect the ones you use in *Settings › AI Coding Tools*.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-agents-dark.png"><img src="../media/screens/settings-agents-light.png" width="100%" alt="The AI Coding Tools tab, with Claude Code and a list of the other tools"></picture>

## Connect one

1. Pick the tool and choose **Install**.
2. Start a **new** session in that tool.
3. For **Codex**, run `/hooks` inside it and trust the entries of Clawd. Codex does not run hooks that you have not reviewed.

*Repair* puts back entries that something else changed. *Remove* takes them out. Turning a tool off here only pauses it: its entries stay where they are.

**Claude Code** has two more switches: *Manage hooks automatically* puts its entries back if something else removed them, and *Start with Claude Code* opens the app when a session starts.

### What changes in your files

The app adds its own entries to the tool's configuration (for Claude Code, `~/.claude/settings.json`) and touches nothing else there. It keeps a copy on the first installation. A file that it cannot read is left alone and reported.

## The tools

**Bubbles** means that the pet can answer that tool's permission requests. For the others it shows what they are doing, and you answer in the tool.

| Tool | Bubbles | Subagents | How it hears |
|---|:-:|:-:|---|
| **Claude Code** | ✅ | ✅ | Hooks |
| **Antigravity CLI** |  | ✅ | Hooks |
| **CodeBuddy** | ✅ |  | Hooks |
| **CodeWhale** |  |  | Hooks |
| **Codex CLI** | ✅ | ✅ | Hooks and its log |
| **Copilot CLI** | ✅ | ✅ | Hooks |
| **Cursor Agent** |  | ✅ | Hooks |
| **DeepSeek Harness (experimental)** | ✅ |  | Plugin |
| **Gemini CLI** |  |  | Hooks |
| **Grok Build** |  |  | Hooks |
| **Hermes Agent** | ✅ |  | Plugin |
| **Kimi Code** | ✅ | ✅ | Hooks |
| **Kiro CLI** |  |  | Hooks |
| **Kiro IDE** |  |  | Hooks |
| **KiroCrew** |  |  | Hooks |
| **MiMo Code** | ✅ |  | Plugin |
| **MiniMax Code** |  |  | Hooks |
| **OMP** |  |  | Extension |
| **OpenClaw** |  |  | Plugin |
| **OpenCode** | ✅ |  | Plugin |
| **Pi** |  |  | Extension |
| **Qoder** |  |  | Hooks |
| **QoderWork** |  |  | Hooks |
| **Qwen Code** | ✅ |  | Hooks |
| **QwenWork** |  |  | Hooks |
| **Reasonix** |  | ✅ | Hooks |
| **TraeCode** |  |  | Hooks |
| **WorkBuddy** |  |  | Hooks |
| **ZCode** | ✅ |  | Hooks |

> [!IMPORTANT]
> Only **Claude Code** was tried in real sessions. The others were tested against recordings of the original app's hooks and stand-ins for the tools. If one does not behave, [tell us](https://github.com/BirdRa1n/clawd-native/issues).

## A tool that is not here

*Add a tool Clawd doesn't know yet* registers an application of your own. It then reports by sending events to the app's local address. [The format is documented](../events.md#a-tool-of-your-own).

---

<div align="center">

← [Sessions](sessions.md) · [**Documentation**](../README.md) · [Away from the desk](channels.md) →

</div>
