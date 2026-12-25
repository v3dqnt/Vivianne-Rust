// The Vivianne app's hands in this browser. It works only in tabs it opened and tabs the person shared with it.
//
// The app listens on 127.0.0.1. Any program on this computer could listen there instead, so before a command is
// obeyed both sides prove they hold the secret the app wrote beside this file (pair.json).

const APP = 'ws://127.0.0.1:47322/vivianne'
const GROUP = 'Vivianne'

let socket = null
let wait = 1000
let acting = 0

// ── Which tabs are Vivianne's. Kept for the browser session: this worker is stopped when it is idle. ──

const state = async () => ({ mine: [], current: null, ...(await chrome.storage.session.get(['mine', 'current'])) })

async function take(tabId) {
  const { mine } = await state()
  await chrome.storage.session.set({ mine: [...new Set([...mine, tabId])], current: tabId })
  try {
    const tab = await chrome.tabs.get(tabId)
    const group = (await chrome.tabGroups.query({ title: GROUP, windowId: tab.windowId }))[0]
    const groupId = await chrome.tabs.group({ tabIds: tabId, ...(group && { groupId: group.id }) })
    if (!group) await chrome.tabGroups.update(groupId, { title: GROUP, color: 'purple' })
  } catch {
    // The group only shows which tabs are shared; a browser without groups still works.
  }
}

async function drop(tabId) {
  const { mine, current } = await state()
  await chrome.storage.session.set({ mine: mine.filter(id => id !== tabId), current: current === tabId ? null : current })
}

chrome.tabs.onRemoved.addListener(drop)
// A tab that one of Vivianne's actions opened is Vivianne's. One the person opens from a shared tab is not.
chrome.tabs.onCreated.addListener(async tab => {
  if (acting && tab.openerTabId && (await state()).mine.includes(tab.openerTabId)) await take(tab.id)
})

function allowed(url, sites) {
  let at
  try { at = new URL(url) } catch { return false }
  if (!/^https?:$/.test(at.protocol)) return false
  const list = (sites ?? '').split(',').map(s => s.trim().toLowerCase()).filter(Boolean)
  return !list.length || list.some(s => (s.startsWith('*.') ? at.hostname === s.slice(2) || at.hostname.endsWith(s.slice(1)) : at.hostname === s))
}

async function tab(sites) {
  const { mine, current } = await state()
  if (!mine.includes(current)) throw new Error('No tab is open for Vivianne. Open a page, or ask the person to press "Share this tab" in the Vivianne extension.')
  const found = await chrome.tabs.get(current)
  if (!allowed(found.url, sites)) throw new Error('This tab is on a page outside the allowed sites, so it cannot be used.')
  return found
}

function loaded(tabId) {
  return new Promise(resolve => {
    const done = () => { chrome.tabs.onUpdated.removeListener(heard); clearTimeout(timer); resolve() }
    const heard = (id, info) => { if (id === tabId && info.status === 'complete') done() }
    const timer = setTimeout(done, 20000)
    chrome.tabs.onUpdated.addListener(heard)
    chrome.tabs.get(tabId).then(t => t.status === 'complete' && done(), done)
  })
}

// ── Into the page ──

async function inPage(tabId, name, args = [], frameId) {
  const target = frameId === undefined ? { tabId, allFrames: true } : { tabId, frameIds: [frameId] }
  await chrome.scripting.executeScript({ target, files: ['page.js'] })
  const got = await chrome.scripting.executeScript({
    target,
    func: (name, args) => {
      try { return { ok: globalThis.viv[name](...args) } } catch (e) { return { error: e.message } }
    },
    args: [name, args],
  })
  return got.map(g => ({ frameId: g.frameId, ...(g.result ?? { error: 'The page did not answer' }) }))
}

const frameOf = ref => Number(/^f(\d+)e/.exec(ref)?.[1] ?? 0)

async function act(p, name, ...args) {
  const at = await tab(p.sites)
  const ref = p.selector ? String(p.selector).replace(/^@/, '') : null
  const frame = ref ? frameOf(ref) : 0
  if (name === 'click' || name === 'press') {
    const frames = await inPage(at.id, 'forms')
    args.push(frames.filter(f => f.frameId !== frame).flatMap(f => f.ok ?? []))
  }
  const [got] = await inPage(at.id, name, args, frame)
  if (got.error) throw new Error(got.error)
  if (got.ok.theirs) return { needsPerson: got.ok.theirs, host: new URL(at.url).hostname }
  if (got.ok.open) return open({ ...p, url: got.ok.open })
  await new Promise(r => setTimeout(r, 300))
  await loaded(at.id)
  return { text: `${got.ok.did}. Now at ${(await chrome.tabs.get(at.id)).url}` }
}

async function open(p) {
  const url = /^[a-z][a-z-]*:(?!\d)/i.test(p.url) ? p.url : `${/^(localhost|127\.)/.test(p.url) ? 'http' : 'https'}://${p.url}`
  if (!allowed(url, p.sites)) throw new Error('That address is not one of the allowed sites.')
  const made = await chrome.tabs.create({ url, active: true })
  await take(made.id)
  await loaded(made.id)
  const now = await tab(p.sites)
  return { text: `Opened ${now.title}\n${now.url}` }
}

const ref = p => String(p.selector ?? '').replace(/^@/, '')

const TOOLS = {
  open,
  async snapshot(p) {
    const at = await tab(p.sites)
    const frames = await chrome.scripting.executeScript({ target: { tabId: at.id, allFrames: true }, func: () => innerWidth > 1 && innerHeight > 1 })
    const parts = []
    const forms = new Set()
    let cut = false
    for (const { frameId, result } of frames) {
      if (!result) continue
      const [got] = await inPage(at.id, 'snapshot', [frameId ? `f${frameId}` : '', 300], frameId).catch(() => [{}])
      if (!got?.ok) continue
      parts.push(...(frameId && got.ok.lines.length ? ['(in a frame)'] : []), ...got.ok.lines)
      got.ok.forms.forEach(f => forms.add(f))
      cut ||= got.ok.cut
    }
    return { text: `${at.title}\n${at.url}\n\n${parts.join('\n')}${cut ? '\n(there is more on the page: scroll or use find)' : ''}`, forms: [...forms], host: new URL(at.url).hostname }
  },
  click: p => act(p, 'click', ref(p)),
  fill: p => act(p, 'fill', ref(p), String(p.text ?? '')),
  select: p => act(p, 'select', ref(p), String(p.value ?? '')),
  press: p => act(p, 'press', String(p.key), p.selector ? ref(p) : null),
  scroll: p => act(p, 'scroll', p.direction === 'up' ? 'up' : 'down'),
  async find(p) {
    const got = await inPage((await tab(p.sites)).id, 'search', [String(p.text ?? '')])
    return { text: got.flatMap(g => g.ok ?? []).slice(0, 20).join('\n') || 'Not on the page.' }
  },
  async get_text(p) {
    const at = await tab(p.sites)
    const got = await inPage(at.id, 'text', [], 0)
    return { text: `${at.title}\n${at.url}\n\n${got[0].ok ?? ''}` }
  },
  async get_url(p) { return { text: (await tab(p.sites)).url } },
  async wait_for_text(p) {
    const until = Date.now() + 15000
    do {
      const got = await inPage((await tab(p.sites)).id, 'search', [String(p.text ?? '')]).catch(() => [])
      if (got.some(g => g.ok?.length)) return { text: 'It is on the page.' }
      await new Promise(r => setTimeout(r, 500))
    } while (Date.now() < until)
    throw new Error('It did not appear within 15 seconds.')
  },
  back: p => move(p, id => chrome.tabs.goBack(id)),
  forward: p => move(p, id => chrome.tabs.goForward(id)),
  reload: p => move(p, id => chrome.tabs.reload(id)),
  async close(p) {
    const { mine, current } = await state()
    if (mine.includes(current)) await chrome.tabs.remove(current)
    return { text: 'Closed.' }
  },
}

async function move(p, go) {
  const at = await tab(p.sites)
  await go(at.id)
  await loaded(at.id)
  return { text: `Now at ${(await tab(p.sites)).url}` }
}

// ── The connection ──

const hex = bytes => [...new Uint8Array(bytes)].map(b => b.toString(16).padStart(2, '0')).join('')

async function proof(text) {
  const { secret } = await (await fetch(chrome.runtime.getURL('pair.json'))).json()
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign'])
  return hex(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(text)))
}

function browserName() {
  for (const [mark, name] of [['OPR/', 'Opera'], ['Vivaldi/', 'Vivaldi'], ['Arc/', 'Arc']]) if (navigator.userAgent.includes(mark)) return name
  return navigator.userAgentData?.brands.find(b => !/chromium|not.?a.?brand/i.test(b.brand))?.brand ?? 'Chromium'
}

const show = connected => {
  chrome.storage.session.set({ connected })
  chrome.action.setBadgeText({ text: connected ? '' : '!' })
}

function connect() {
  if (socket && socket.readyState <= WebSocket.OPEN) return
  const mine = new WebSocket(APP)
  socket = mine
  const nonce = hex(crypto.getRandomValues(new Uint8Array(32)))
  let trusted = false
  let expected = null
  mine.onclose = () => {
    if (socket === mine) show(false)
    setTimeout(connect, wait)
    wait = Math.min(wait * 2, 15000)
  }
  mine.onmessage = async event => {
    const said = JSON.parse(event.data)
    if (said.type === 'challenge') {
      // Worked out before saying hello: a command may follow `ready` at once, and must not find us still checking.
      expected = await proof(`app:${nonce}`)
      return mine.send(JSON.stringify({ type: 'hello', proof: await proof(`extension:${said.nonce}`), nonce, browser: browserName() }))
    }
    if (said.type === 'ready') {
      trusted = expected !== null && said.proof === expected
      if (!trusted) return mine.close()
      wait = 1000
      return show(true)
    }
    if (!trusted || !said.id) return
    let answer
    acting++
    try {
      if (!Object.hasOwn(TOOLS, said.method)) throw new Error(`This browser extension has no ${said.method}`)
      answer = { result: await TOOLS[said.method](said.params ?? {}) }
    } catch (e) {
      answer = { error: String(e?.message ?? e) }
    } finally {
      acting--
    }
    mine.send(JSON.stringify({ id: said.id, ...answer }))
  }
}

// The popup: share the tab in front, or take it back.
chrome.runtime.onMessage.addListener((said, _from, reply) => {
  ;(async () => {
    const [front] = await chrome.tabs.query({ active: true, lastFocusedWindow: true })
    const shared = (await state()).mine.includes(front?.id)
    if (said === 'toggle' && front) {
      if (shared) { await drop(front.id); await chrome.tabs.ungroup(front.id).catch(() => {}) } else await take(front.id)
    }
    reply({ shared: said === 'toggle' ? !shared : shared, connected: !!(await chrome.storage.session.get('connected')).connected })
  })()
  return true
})

// The alarm wakes this worker to connect again after the browser has stopped it.
chrome.alarms.create('connect', { periodInMinutes: 0.5 })
chrome.alarms.onAlarm.addListener(connect)
chrome.runtime.onStartup.addListener(connect)
chrome.runtime.onInstalled.addListener(connect)
connect()
