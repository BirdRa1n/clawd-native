// Tells the pet what DeepSeek Harness is doing, from inside it, and lets the pet answer its
// ordinary approvals. Sends ids, states, tool names, titles and how full the context is; never
// what was written. Questions stay in DeepSeek Harness.
//
// An approval without a clear answer from the app goes on to DeepSeek Harness's own.
//
// Adapted from hooks/dsh-clawd-bridge of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'

export const name = 'clawd-native-bridge'

const APP = 'clawd-native'
const AGENT = 'deepseek-harness'
const POST_MS = 250
const ASK_MS = 590_000
const MAX_QUEUE = 64

function clean(value, max) {
  if (typeof value !== 'string') return undefined
  const text = value.replace(/[\p{Cc}\p{Bidi_Control}]+/gu, ' ').replace(/\s+/g, ' ').trim()
  return Array.from(text).slice(0, max).join('') || undefined
}

function readPort() {
  try {
    const file = path.join(os.homedir(), '.clawd-native', 'runtime.json')
    const { app, port, ownerPid } = JSON.parse(fs.readFileSync(file, 'utf8'))
    if (app !== APP || !Number.isInteger(port) || port < 1 || port > 65535) return null
    process.kill(ownerPid, 0)
    return port
  } catch {
    return null
  }
}

/** The answer's text, or `null` for no answer. */
export function post(route, body, timeout, signal) {
  return new Promise((resolve) => {
    const port = readPort()
    if (!port || signal?.aborted) return resolve(null)
    const request = http.request({ host: '127.0.0.1', port, path: route, method: 'POST', signal,
      headers: { 'Content-Type': 'application/json' } }, (response) => {
      let text = ''
      response.on('data', (chunk) => { if (text.length < 65536) text += chunk })
      response.on('end', () => finish(response.statusCode === 200 ? text : null))
      response.on('error', () => finish(null))
    })
    const timer = setTimeout(() => request.destroy(), timeout)
    const finish = (answer) => {
      clearTimeout(timer)
      resolve(answer)
    }
    request.on('error', () => finish(null))
    request.on('close', () => finish(null))
    request.end(JSON.stringify(body))
  })
}

function sessionId(raw) {
  const id = clean(raw, 200) || 'default'
  return id.startsWith(`${AGENT}:`) ? id : `${AGENT}:${id}`
}

function common(session, rawId = session?.id) {
  const cwd = clean(session?.header?.cwd, 4096)
  return {
    agent_id: AGENT,
    session_id: sessionId(rawId),
    hook_pid: process.pid,
    cwd,
    folder: cwd && clean(path.basename(cwd), 80),
    subagent_session: session?.header?.origin === 'subagent',
  }
}

/** `{ event, state, tool }` for an event of a session, or `null` to say nothing. */
export function translate(event) {
  const data = event?.data
  switch (event?.type) {
    case 'turn/start':
      return { event: 'UserPromptSubmit', state: 'thinking' }
    case 'tool/call':
      return { event: 'PreToolUse', state: 'working', tool: clean(data?.name, 160) }
    case 'tool/result': {
      const message = data?.message
      const flagged = Array.isArray(message?.content) && message.content.some((item) => item?.isError === true)
      return data?.error || message?.isError === true || flagged
        ? { event: 'PostToolUseFailure', state: 'error' }
        : { event: 'PostToolUse', state: 'working' }
    }
    case 'turn/end': {
      const reason = data?.reason && typeof data.reason === 'object' ? data.reason.kind : data?.reason
      return clean(reason, 80)?.toLowerCase() === 'error'
        ? { event: 'StopFailure', state: 'error' }
        : { event: 'Stop', state: 'attention' }
    }
    default:
      return null
  }
}

/** As DeepSeek Harness's own meter; `undefined` until it knows both numbers. */
export function contextOf(pressure) {
  const used = pressure?.projectedTokens ?? pressure?.pressureTokens
  const limit = pressure?.contextWindow
  if (!Number.isFinite(used) || used < 0 || !Number.isFinite(limit) || limit <= 0) return undefined
  return { used, limit, percent: Math.min(100, Math.round((used / limit) * 100)) }
}

/** `allowed-once`, `rejected`, or `null` for anything but a clear answer. */
export function decisionFrom(text) {
  try {
    const output = JSON.parse(text).hookSpecificOutput
    if (output.hookEventName !== 'PermissionRequest') return null
    return { allow: 'allowed-once', deny: 'rejected' }[output.decision.behavior] ?? null
  } catch {
    return null
  }
}

export function apply(ctx, _config, send = post) {
  if (typeof ctx?.on !== 'function') return
  const life = new AbortController()
  const waiting = []
  let sending = false
  let projections = null

  // One at a time and in order, so a late event never wakes an ended session.
  const drain = async () => {
    if (sending) return
    sending = true
    while (waiting.length && !life.signal.aborted) await send('/state', waiting.shift(), POST_MS, life.signal)
    sending = false
  }
  const tell = (session, mapped) => {
    if (waiting.length >= MAX_QUEUE) {
      const tool = waiting.findIndex((body) => body.state === 'working')
      waiting.splice(Math.max(tool, 0), 1)
    }
    let known = {}
    try {
      known = projections?.snapshot(session, ['title', 'contextPressure'])?.values ?? {}
    } catch {}
    waiting.push({
      ...common(session),
      event: mapped.event,
      state: mapped.state,
      tool_name: mapped.tool,
      session_title: clean(known.title, 80),
      context_usage: contextOf(known.contextPressure),
    })
    void drain()
  }
  // What a listener throws could stop DeepSeek Harness's own work.
  const safely = (work) => (...args) => {
    try {
      if (!life.signal.aborted) work(...args)
    } catch {}
  }

  ctx.on('session/created', safely((session) => tell(session, { event: 'SessionStart', state: 'idle' })))
  ctx.on('session/disposed', safely((session) => tell(session, { event: 'SessionEnd', state: 'sleeping' })))
  ctx.on('session/event', safely((session, event) => {
    const mapped = translate(event)
    if (mapped) tell(session, mapped)
  }))

  ctx.inject?.(['sessionProjections'], (inner) => {
    projections = inner?.sessionProjections ?? null
    inner?.effect?.(() => () => { projections = null }, 'clawd-native projections')
  })
  ctx.inject?.(['approval'], (inner) => {
    inner?.on?.('approval/request', async (request, next) => {
      if (request?.signal?.aborted) return 'cancelled'
      if (life.signal.aborted) return next()
      let answer = null
      try {
        const signals = [life.signal, request?.signal].filter(Boolean)
        const session = request?.agent?.session
        const reason = clean(request?.reason, 500)
        answer = decisionFrom(await send('/permission', {
          ...common(session, session?.id ?? request?.agent?.id),
          hook_event_name: 'PermissionRequest',
          tool_name: clean(request?.toolName, 160) || 'unknown',
          tool_use_id: clean(request?.callId, 200),
          tool_input: reason ? { reason } : {},
        }, ASK_MS, AbortSignal.any(signals)))
      } catch {}
      if (request?.signal?.aborted) return 'cancelled'
      return answer && !life.signal.aborted ? answer : next()
    }, { prepend: true })
  })
  ctx.effect?.(() => () => {
    life.abort()
    waiting.length = 0
  }, 'clawd-native bridge')
}

export default apply
