// A small client for the Vivianne micro-app API. Node 22+, no dependencies. See building-apps.md.
//
//   import { connect } from './sdk.mjs'
//   const app = await connect({ id: 'my-app', name: 'My app', version: '0.1.0', capabilities: ['tools'] })
//   await app.tool({ name: 'hi', description: 'Say hi.' }, async () => ({ text: 'hi' }))
import { readFileSync, writeFileSync, existsSync, mkdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

export class ApiError extends Error {
  constructor(code, message) {
    super(message)
    this.code = code
  }
}

/** Connects, pairs if needed and waits until the person approves. `onPending(code)` is told what to run. */
export async function connect(manifest, { home, onPending = defaultPending(manifest.id), pollMs = 2000 } = {}) {
  home ??= process.env.VIV_HOME ?? join(homedir(), '.viv')
  const { url } = JSON.parse(readFileSync(join(home, 'apps', 'endpoint.json'), 'utf8'))
  const tokenFile = join(home, 'apps', `${manifest.id}.token`)
  const ws = new WebSocket(url)
  await new Promise((resolve, reject) => {
    ws.onopen = resolve
    ws.onerror = () => reject(new Error(`cannot reach ${url}; is Vivianne running?`))
  })
  let next = 1
  const waiting = new Map()
  const handlers = new Map()
  const listeners = new Map()
  const sessions = new Map() // session_id -> { onEvent, resolve } or a buffer of early events
  ws.onmessage = async ({ data }) => {
    const m = JSON.parse(data)
    if (m.method === 'tool.call') {
      const run = handlers.get(m.params.name)
      let reply
      try {
        if (!run) throw new Error(`no tool ${m.params.name}`)
        reply = { result: await run(m.params.arguments ?? {}) }
      } catch (e) {
        reply = { result: { text: String(e.message ?? e), is_error: true } }
      }
      ws.send(JSON.stringify({ jsonrpc: '2.0', id: m.id, ...reply }))
    } else if (m.method === 'session.event') {
      const { session_id: id, event } = m.params
      const s = sessions.get(id)
      if (Array.isArray(s)) s.push(event) // arrived before session() registered it
      else if (s) deliver(id, s, event)
      for (const fn of listeners.get(m.method) ?? []) fn(m.params)
    } else if (m.method) {
      for (const fn of listeners.get(m.method) ?? []) fn(m.params)
    } else if (waiting.has(m.id)) {
      const { resolve, reject } = waiting.get(m.id)
      waiting.delete(m.id)
      m.error ? reject(new ApiError(m.error.code, m.error.message)) : resolve(m.result)
    }
  }
  const deliver = (id, s, event) => {
    s.onEvent(event)
    if (['done', 'stopped', 'failed'].includes(event.type)) {
      sessions.delete(id)
      s.resolve({ session_id: id, end: event })
    }
  }
  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++
      waiting.set(id, { resolve, reject })
      ws.send(JSON.stringify({ jsonrpc: '2.0', id, method, params }))
    })

  let token = existsSync(tokenFile) ? readFileSync(tokenFile, 'utf8').trim() : undefined
  let hello = await call('hello', { api_version: 1, manifest, token })
  if (hello.token) {
    token = hello.token
    mkdirSync(join(home, 'apps'), { recursive: true })
    writeFileSync(tokenFile, hello.token, { mode: 0o600 })
  }
  let told = false
  while (hello.status !== 'approved') {
    if (hello.status === 'disabled') throw new Error('the person switched this app off')
    if (!told) (told = true), onPending(hello.pairing_code)
    await new Promise(r => setTimeout(r, pollMs))
    hello = await call('hello', { api_version: 1, manifest, token })
  }

  const tools = []
  return {
    granted: hello.granted,
    projects: hello.projects,
    call,
    on: (method, fn) => listeners.set(method, [...(listeners.get(method) ?? []), fn]),
    /** Offers a tool to the agent; `run(args)` returns `{text, is_error?}` (or any JSON). */
    async tool(decl, run) {
      handlers.set(decl.name, run)
      tools.push({ name: decl.name, description: decl.description, input_schema: decl.input_schema })
      await call('tools.register', { tools })
    },
    /** A folder for the app's own files, under Vivianne's home: the app's own (no argument), or one project's. */
    storeDir: async project => (await call('store.dir', project ? { project } : {})).path,
    complete: p => call('model.complete', p),
    remember: (workspace, text) => call('memory.write', { workspace, text }),
    recall: (workspace, query, limit) => call('memory.search', { workspace, query, limit }),
    /** Starts an agent run; resolves with the final event type when it ends. `onEvent` sees each event. */
    async session(p, onEvent = () => {}) {
      const { session_id } = await call('session.start', p)
      const early = sessions.get(session_id) ?? []
      return new Promise(resolve => {
        const s = { onEvent, resolve }
        sessions.set(session_id, s)
        for (const event of early) deliver(session_id, s, event)
      })
    },
    cancel: session_id => call('session.cancel', { session_id }),
    close: () => ws.close(),
  }
}

const defaultPending = id => code =>
  console.log(`Waiting for approval. Run: viv apps approve ${id} --project <folder> --code ${code}`)
