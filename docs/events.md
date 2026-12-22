# Events and protocol

<p align="center"><img src="media/pet/thinking.png" width="160" alt="Clawd thinking"></p>

How the tools talk to the app. All of it is on `127.0.0.1`.

## Finding the app

The app listens on the first free port from **23433 to 23437**, or on another one that the system gives, and writes it down in `~/.clawd-native/runtime.json`, which only your user can read:

```json
{ "app": "clawd-native", "port": 23433, "ownerPid": 4242 }
```

The file goes away when you quit the app, but it can outlive a crash. So every answer carries the header `x-clawd-native-server: clawd-native`, and a hook can tell that it is talking to the app.

## Routes

| Route | For | Largest body |
|---|---|---|
| `GET /state` | Is the app there? | |
| `POST /state` | Something happened | 16 KiB |
| `POST /permission` | May I? The connection stays open for up to 610 s | 512 KiB |

| Answer | Means |
|---|---|
| `200` | Received |
| `204` | Received, but it is of a tool that the app does not follow |
| `400` | Not valid |
| `403` | It came from a web page (`Origin`) or with another host name |
| `404`, `405` | No such route or method |
| `413`, `415`, `431` | Body too large, not JSON, headers too large |

## An event

```bash
PORT=$(node -p 'JSON.parse(fs.readFileSync(os.homedir()+"/.clawd-native/runtime.json")).port')
curl -i "http://127.0.0.1:$PORT/state" -H 'content-type: application/json' -d '{
  "state": "working",
  "event": "PreToolUse",
  "session_id": "demo-1",
  "agent_id": "claude-code",
  "session_title": "Water the test suite",
  "folder": "greenhouse"
}'
```

| Field | | |
|---|---|---|
| `state` | Required | One of the [states](#states) |
| `event` | Required | The name of what happened, as in the table below |
| `session_id` | Required | Up to 512 bytes, without control characters |
| `agent_id` | Required | From the [table of tools](../crates/agents/src/registry.json), or a registered `custom-…` |
| `session_title`, `folder`, `model` | Optional | Up to 200 characters are kept |
| `cwd` | Optional | A full path, for *Open Folder* and *Resume* |
| `context_usage` | Optional | `{"used": 84000, "limit": 200000, "percent": 42}` |
| `tool_name`, `tool_use_id`, `prompt_id`, `subagent_id` | Optional | To follow what starts and ends |

All the fields are in [`report.rs`](../crates/server/src/report.rs).

## States

<picture><source media="(prefers-color-scheme: dark)" srcset="media/art/sleep-dark.svg"><img src="media/art/sleep-light.svg" width="100%" alt="The steps in which the pet falls asleep"></picture>

| State | Priority | Lasts | With Claude Code |
|---|:-:|---|---|
| `error` | 9 | 5 s | `PostToolUseFailure`, `StopFailure` |
| `notification` | 8 | 5 s | `Notification`, `Elicitation` |
| `sweeping` | 7 | Until the next event, 5 min at most | `PreCompact`, `/clear` |
| `attention` | 6 | 4 s | `Stop` |
| `carrying` | 5 | 3 s | None: see below |
| `juggling` | 5 | While it goes on | `SubagentStart` |
| `executing` | 4 | While it goes on | |
| `working` | 3 | While it goes on | `PreToolUse`, `PostToolUse`, `SubagentStop` |
| `thinking` | 2 | While it goes on | `UserPromptSubmit`, `PostToolBatch`, `PostCompact` |
| `idle` | 1 | | `SessionStart` |
| `yawning`, `dozing`, `collapsing`, `sleeping`, `waking` | 0 | | `SessionEnd` ends the session |

When several sessions run, the pet shows the state with the highest priority. States that play once then give way to what goes on. A theme may set other times.

The hook for `WorktreeCreate` is left out on purpose: in Claude Code, whoever answers that hook has to create the worktree.

## A permission request

<picture><source media="(prefers-color-scheme: dark)" srcset="media/art/permission-dark.svg"><img src="media/art/permission-light.svg" width="100%" alt="How a request is decided"></picture>

Claude Code calls `POST /permission` itself, with its own `PermissionRequest` body. The answer has the format it expects:

```json
{ "hookSpecificOutput": { "hookEventName": "PermissionRequest",
    "decision": { "behavior": "allow" } } }
```

| Your choice | `decision` |
|---|---|
| Allow | `{"behavior": "allow"}` |
| Always allow… | The same, with the suggestion in `updatedPermissions` |
| Answer a question | The same, with the answers in `updatedInput` |
| Deny | `{"behavior": "deny"}` |
| Suggest changes to a plan | `{"behavior": "deny", "message": "…"}` |

**There is no answer for "I do not know".** The app closes the connection without a body and the agent asks in its own way. That is what happens in Do Not Disturb, when the app ends, when the time runs out and when the request makes no sense.

Tools with another way of asking go through a [hook of ours](../hooks), which speaks to them and follows the same rule.

## A tool of your own

1. *Settings › AI Coding Tools › Add a tool Clawd doesn't know yet* registers it and gives it an id that starts with `custom-`.
2. Send events with that `agent_id`, as above.

An event with an id that is not registered is answered with `204` and dropped.

---

<div align="center">

← [Architecture](03-architecture.md) · [**Documentation**](README.md) · [Security](security.md) →

</div>
