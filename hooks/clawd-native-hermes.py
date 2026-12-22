"""Tells the pet what Hermes Agent is doing, from inside it.

Sends ids, states, tool names and the folder's name; never what was written. Two things may wait
for the user's answer: Hermes's own question (``clarify``), and the tools named in
``CLAWD_HERMES_PERMISSION_TOOLS`` (names between commas), which nobody has asked about by default.

Adapted from hooks/hermes-plugin of https://github.com/rullerzhou-afk/clawd-on-desk
SPDX-License-Identifier: AGPL-3.0-only
"""
import json
import os
import queue
import threading
from http.client import HTTPConnection
from pathlib import Path

AGENT = "hermes"
APP = "clawd-native"
POST_SECONDS = 0.25
ASK_SECONDS = 590.0
MAX_ID = 256
MAX_BODY = 400_000
MAX_QUEUE = 256

EVENTS = {
    "on_session_start": ("SessionStart", "idle"),
    "pre_llm_call": ("UserPromptSubmit", "thinking"),
    "post_llm_call": ("Stop", "attention"),
    "pre_tool_call": ("PreToolUse", "working"),
    "post_tool_call": ("PostToolUse", "working"),
    # The end of a turn, not of the session.
    "on_session_end": ("Stop", "attention"),
    "on_session_finalize": ("SessionEnd", "sleeping"),
    "on_session_reset": ("SessionStart", "idle"),
}
TOOL_EVENTS = ("pre_tool_call", "post_tool_call")

_lock = threading.Lock()
_active = ""
_by_task = {}
_known = set()
_posts = queue.Queue(MAX_QUEUE)
_sender = None


def _id(value):
    text = str(value).strip() if isinstance(value, (str, int)) else ""
    return text if text and len(text) <= MAX_ID and text.isprintable() else ""


def _remote():
    """On a computer that the app reaches through SSH, the port and secret of the tunnel's end."""
    try:
        with open(Path.home() / ".clawd-native" / "remote.json", encoding="utf-8") as file:
            remote = json.load(file)
        port, secret = remote.get("port"), remote.get("secret")
        fine = remote.get("app") == APP and isinstance(port, int) and 0 < port < 65536
        fine = fine and isinstance(secret, str) and len(secret) == 32 and secret.isalnum()
        return (port, "/" + secret) if fine else None
    except Exception:
        return None


def _port():
    """The app's port, only while the app that wrote it lives."""
    try:
        with open(Path.home() / ".clawd-native" / "runtime.json", encoding="utf-8") as file:
            runtime = json.load(file)
        port, owner = runtime.get("port"), runtime.get("ownerPid")
        if runtime.get("app") != APP or not isinstance(port, int) or not 0 < port < 65536:
            return None
        if not isinstance(owner, int) or owner <= 0:
            return None
        try:
            os.kill(owner, 0)
        except PermissionError:
            pass
        return port
    except Exception:
        return None


def _post(route, body, seconds):
    """The answer's text, or None. No proxy is ever used."""
    port, secret = _remote() or (_port(), "")
    if port is None:
        return None
    data = json.dumps(body).encode("utf-8")
    if len(data) > MAX_BODY:
        return None
    connection = HTTPConnection("127.0.0.1", port, timeout=seconds)
    try:
        connection.request("POST", route + secret, data, {"Content-Type": "application/json"})
        response = connection.getresponse()
        text = response.read(65536).decode("utf-8")
        return text if response.status == 200 else None
    except Exception:
        return None
    finally:
        connection.close()


def _send_all():
    while True:
        _post("/state", _posts.get(), POST_SECONDS)
        _posts.task_done()


def _send(body):
    """In order, and without holding Hermes."""
    global _sender
    with _lock:
        if _sender is None or not _sender.is_alive():
            _sender = threading.Thread(target=_send_all, name="clawd-native", daemon=True)
            _sender.start()
    try:
        _posts.put_nowait(body)
    except queue.Full:
        pass


def _session(event, kwargs):
    """Tool events often leave the session out: the task, or the one now active, says it."""
    global _active
    task = _id(kwargs.get("task_id"))
    explicit = _id(kwargs.get("session_id")) or _id(kwargs.get("session_key"))
    with _lock:
        if explicit:
            if event == "on_session_reset":
                _by_task.clear()
            if event not in TOOL_EVENTS and event != "on_session_finalize":
                _active = explicit
            if len(_known) > 256:
                _known.clear()
            _known.add(explicit)
            if task:
                if len(_by_task) > 256:
                    _by_task.clear()
                _by_task[task] = explicit
            return explicit
        if task in _by_task:
            return _by_task[task]
        if event in TOOL_EVENTS and task in _known:
            return task
        if event in TOOL_EVENTS:
            thread = _id(os.environ.get("HERMES_SESSION_KEY"))
            if thread:
                return thread
        if event == "pre_tool_call" and task and _active:
            _by_task[task] = _active
            return _active
        parent = _id(kwargs.get("parent_session_id"))
        if parent:
            return parent
        if event == "post_tool_call" and task:
            return ""
        if _active:
            return _active
    return "" if event in TOOL_EVENTS else task or "default"


def _failed(result):
    if isinstance(result, str):
        try:
            result = json.loads(result)
        except Exception:
            return '"error"' in result[:500].lower()
    if not isinstance(result, dict):
        return False
    code = result.get("exit_code")
    return bool(result.get("error")) or (isinstance(code, int) and code != 0)


def body_for(event, kwargs):
    """What the app gets for a Hermes hook, or None."""
    global _active
    session = _session(event, kwargs)
    if not session:
        return None
    name, state = EVENTS[event]
    if event == "post_tool_call" and _failed(kwargs.get("result")):
        name, state = "PostToolUseFailure", "error"
    if event == "on_session_end" and kwargs.get("completed") is False and kwargs.get("interrupted") is not True:
        name, state = "StopFailure", "error"
    body = {
        "agent_id": AGENT,
        "event": name,
        "state": state,
        "session_id": f"{AGENT}:{session}",
        "folder": os.path.basename(os.getcwd())[:80] or None,
        "hook_pid": os.getpid(),
    }
    tool = _id(kwargs.get("tool_name"))
    if tool:
        body["tool_name"] = tool
    if event == "on_session_finalize":
        with _lock:
            _known.discard(session)
            for task in [task for task, owner in _by_task.items() if owner == session]:
                del _by_task[task]
            if _active == session:
                _active = ""
    return body


def _tell(event, kwargs):
    try:
        body = body_for(event, kwargs)
        if body:
            _send(body)
    except Exception:
        pass


def _ask(tool, tool_input, kwargs):
    """The app's decision, or None for anything but a clear one."""
    try:
        text = _post("/permission", {
            "hook_event_name": "PermissionRequest",
            "agent_id": AGENT,
            "session_id": f"{AGENT}:{_session('pre_tool_call', kwargs) or 'default'}",
            "tool_name": tool,
            "tool_input": tool_input,
        }, ASK_SECONDS)
        output = json.loads(text)["hookSpecificOutput"]
        decision = output["decision"]
        fine = output["hookEventName"] == "PermissionRequest" and decision["behavior"] in ("allow", "deny")
        return decision if fine else None
    except Exception:
        return None


def _clarify(kwargs):
    """Hermes has no way for a plugin to answer a tool: the answer goes back as the reason for not
    running it, which the model reads. Without an answer, Hermes asks by itself."""
    args = kwargs.get("args") if isinstance(kwargs.get("args"), dict) else {}
    question = str(args.get("question") or "").strip()
    choices = args.get("choices") if isinstance(args.get("choices"), list) else []
    choices = [str(choice).strip() for choice in choices if str(choice).strip()]
    if not question:
        return None
    asked = {"questions": [{"question": question, "options": [{"label": choice} for choice in choices]}]}
    decision = _ask("AskUserQuestion", asked, kwargs)
    if decision is None:
        return None
    if decision["behavior"] == "deny":
        return {"action": "block", "message": "User cancelled the clarification"}
    updated = decision.get("updatedInput")
    answers = updated.get("answers") if isinstance(updated, dict) else None
    answer = answers.get(question) if isinstance(answers, dict) else None
    if isinstance(answer, str) and answer.strip():
        return {"action": "block", "message": f"User selected: {answer}"}
    return None


def _gate(tool, kwargs):
    """A tool the user chose to be asked about: without a clear yes it does not run."""
    args = kwargs.get("args") if isinstance(kwargs.get("args"), dict) else {}
    try:
        args = json.loads(json.dumps(args, default=str))
    except Exception:
        args = {}
    decision = _ask(tool, args, kwargs)
    if decision is None:
        return {"action": "block", "message": "The desktop pet gave no answer. Try again after allowing the tool there."}
    if decision["behavior"] == "allow":
        return None
    message = decision.get("message")
    return {"action": "block", "message": message if isinstance(message, str) and message else "User denied this tool"}


def _gated():
    names = os.environ.get("CLAWD_HERMES_PERMISSION_TOOLS", "")
    return {name.strip() for name in names.split(",") if name.strip()}


def callback(event):
    def run(**kwargs):
        _tell(event, kwargs)
        if event != "pre_tool_call":
            return None
        tool = kwargs.get("tool_name")
        if tool == "clarify":
            try:
                return _clarify(kwargs)
            except Exception:
                return None
        if isinstance(tool, str) and tool in _gated():
            return _gate(tool, kwargs)
        return None

    run.__name__ = f"clawd_native_{event}"
    return run


def register(ctx):
    for event in EVENTS:
        ctx.register_hook(event, callback(event))
