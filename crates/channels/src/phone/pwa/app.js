// Clawd phone page: shows sessions and waiting permissions. It sends nothing but the
// acknowledgement of a new token; it cannot allow, deny or answer anything.
"use strict";

(() => {
  const T = JSON.parse(document.getElementById("strings").textContent);
  const CID_KEY = "clawd-cid-v2";
  const CRED_KEY = "clawd-cred-v2";
  const $ = (id) => document.getElementById(id);
  const here = { host: location.hostname, port: location.port || "80" };
  const pwa = window.matchMedia("(display-mode: standalone)").matches || navigator.standalone === true;

  let sessions = {};
  let permissions = new Map();
  let clockOffset = 0;
  let socket = null;
  let backoff = 1000;
  let retryTimer = null;
  let triedPrevious = false;

  function read(key) {
    try { return JSON.parse(localStorage.getItem(key)); } catch { return null; }
  }
  function write(key, value) {
    try {
      localStorage.setItem(key, JSON.stringify(value));
      return JSON.stringify(read(key)) === JSON.stringify(value);
    } catch { return false; }
  }
  function cid() {
    let value = read(CID_KEY);
    if (typeof value === "string" && /^c_[A-Za-z0-9_-]{22}$/.test(value)) return value;
    const bytes = crypto.getRandomValues(new Uint8Array(22));
    const abc = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    value = "c_" + Array.from(bytes, (b) => abc[b & 63]).join("");
    return write(CID_KEY, value) ? value : null;
  }
  function credentials() {
    const c = read(CRED_KEY);
    return c && c.host === here.host && String(c.port) === here.port && typeof c.token === "string" ? c : null;
  }

  function status(text, ok) {
    const el = $("status");
    el.textContent = text;
    el.className = "status " + (ok ? "ok" : "down");
  }
  function showPair(error) {
    $("pair").hidden = false;
    $("sessions-box").hidden = true;
    $("permissions").hidden = true;
    const el = $("pair-error");
    el.hidden = !error;
    el.textContent = error || "";
    status(T.notPaired, false);
  }

  function url(params) {
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    const query = new URLSearchParams({ ...params, proto: "2" });
    const id = cid();
    if (id) query.set("cid", id); else query.delete("proto");
    if (pwa) query.set("mode", "pwa");
    return `${scheme}//${location.host}/ws?${query}`;
  }

  function later() {
    clearTimeout(retryTimer);
    status(T.reconnecting, false);
    retryTimer = setTimeout(connect, backoff);
    backoff = Math.min(backoff * 2, 30000);
  }

  function rotate(message, ws) {
    const old = credentials();
    const sameDevice = old && old.deviceId === message.deviceId;
    if (sameDevice && old.gen >= message.gen) return;
    const next = {
      host: here.host, port: here.port, deviceId: message.deviceId, gen: message.gen,
      token: message.newToken, prevToken: sameDevice ? old.token : null,
    };
    if (!write(CRED_KEY, next)) { showPair(T.storageError); return; }
    try { ws.send(JSON.stringify({ type: "token_rotate_ack" })); } catch {}
    triedPrevious = false;
    ws.onclose = null;
    ws.close(1000);
    connect();
  }

  function pair(code) {
    const id = cid();
    if (!id) { showPair(T.storageError); return; }
    if (socket) { socket.onclose = null; socket.close(1000); }
    const ws = new WebSocket(url({ pair: code }));
    socket = ws;
    status(T.pairing, false);
    ws.onmessage = (event) => {
      let message;
      try { message = JSON.parse(event.data); } catch { return; }
      if (message.type === "token_rotate") rotate(message, ws);
    };
    ws.onclose = (event) => {
      if (event.code === 4004) showPair(T.pairRejected);
      else if (event.code === 4005) showPair(T.deviceLimit);
      else showPair(T.pairFailed);
    };
  }

  function connect() {
    clearTimeout(retryTimer);
    const saved = credentials();
    if (!saved) { showPair(null); return; }
    const token = triedPrevious && saved.prevToken ? saved.prevToken : saved.token;
    const ws = new WebSocket(url({ token }));
    socket = ws;
    ws.onmessage = (event) => {
      let message;
      try { message = JSON.parse(event.data); } catch { return; }
      if (message && typeof message.timestamp === "number") clockOffset = Date.now() - message.timestamp;
      switch (message.type) {
        case "snapshot":
          sessions = message.sessions || {};
          backoff = 1000;
          triedPrevious = false;
          status(T.connected, true);
          $("pair").hidden = true;
          if (location.search) history.replaceState(null, "", "/mobile/");
          render();
          break;
        case "state": sessions[message.sessionId] = message.data; render(); break;
        case "session_deleted": delete sessions[message.sessionId]; render(); break;
        case "permission_snapshot":
          permissions = new Map();
          for (const p of message.permissions || []) permissions.set(p.requestId, p);
          render();
          break;
        case "permission_request": permissions.set(message.permission.requestId, message.permission); render(); break;
        case "permission_dismissed": permissions.delete(message.requestId); render(); break;
        case "token_rotate": rotate(message, ws); break;
        default: break;
      }
    };
    ws.onclose = (event) => {
      if (socket !== ws) return;
      if (event.code === 1008) {
        const now = credentials();
        if (now && now.prevToken && !triedPrevious) { triedPrevious = true; connect(); return; }
        triedPrevious = false;
        showPair(T.accessEnded);
        return;
      }
      if (event.code === 4002 || event.code === 4001) { connect(); return; }
      later();
    };
  }

  function ago(at) {
    const seconds = Math.max(0, Math.round((Date.now() - clockOffset - at) / 1000));
    if (seconds < 60) return T.secondsAgo.replace("{n}", seconds);
    const minutes = Math.round(seconds / 60);
    if (minutes < 60) return T.minutesAgo.replace("{n}", minutes);
    return T.hoursAgo.replace("{n}", Math.round(minutes / 60));
  }

  function item(title, state, meta) {
    const li = document.createElement("li");
    const top = document.createElement("div");
    top.className = "top";
    const t = document.createElement("span");
    t.className = "title";
    t.textContent = title;
    const s = document.createElement("span");
    s.className = "state";
    s.textContent = state;
    top.append(t, s);
    const m = document.createElement("div");
    m.className = "meta";
    m.textContent = meta;
    li.append(top, m);
    return li;
  }

  function render() {
    $("sessions-box").hidden = false;
    const list = $("session-list");
    list.replaceChildren();
    const all = Object.values(sessions).sort((a, b) => (b.updatedAt || 0) - (a.updatedAt || 0));
    for (const s of all) {
      const meta = [s.basename, s.agentId, s.updatedAt ? ago(s.updatedAt) : null].filter(Boolean).join(" · ");
      list.append(item(s.title || s.basename || T.untitled, T.states[s.state] || s.state, meta));
    }
    $("empty").hidden = all.length > 0;
    const waiting = $("permission-list");
    waiting.replaceChildren();
    for (const p of permissions.values()) {
      const meta = [p.folder, p.agentId, T.waiting.replace("{t}", ago(p.presentedAt))].filter(Boolean).join(" · ");
      const li = item(p.toolName, "", meta);
      const summary = document.createElement("div");
      summary.textContent = p.summary;
      li.insertBefore(summary, li.lastChild);
      waiting.append(li);
    }
    $("permissions").hidden = permissions.size === 0;
  }

  $("pair-label").textContent = T.pairLabel;
  $("pair-submit").textContent = T.pairSubmit;
  $("sessions-title").textContent = T.sessions;
  $("permissions-title").textContent = T.permissions;
  $("empty").textContent = T.noSessions;
  $("note").textContent = T.readOnly;
  $("pair-form").addEventListener("submit", (event) => {
    event.preventDefault();
    const code = $("code").value.trim().toUpperCase().replace(/-/g, "");
    if (/^[0-9A-HJKMNP-TV-Z]{8}$/.test(code)) pair(code); else showPair(T.pairRejected);
  });
  setInterval(() => { if (!$("sessions-box").hidden) render(); }, 15000);
  window.addEventListener("storage", (event) => { if (event.key === CRED_KEY && $("pair").hidden === false) connect(); });

  const fromUrl = new URLSearchParams(location.search).get("pair");
  if (fromUrl && !credentials()) pair(fromUrl.toUpperCase().replace(/-/g, ""));
  else connect();
})();
