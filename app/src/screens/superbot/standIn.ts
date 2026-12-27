// A made-up account for tests and pictures: it answers at once, and writes down what it is asked.
import type { BotApps, KnownFact, SuperbotCalls, SuperbotPage, Work } from '../../bridge'
import { standIn as chatStandIn } from '../chat/standIn'
import { createThreadStore } from '../chat/store'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

export function standIn(over: Partial<SuperbotPage> = {}) {
  const now = Date.now()
  const work = (id: string, title: string, rest: Partial<Work>): Work => ({ id, title, at: now, state: 'done', from: 'phone', place: 'this computer', project: null, model: null, thinking: null, thread: null, said: null, pull: null, ask: null, fresh: false, ...rest })
  const page: SuperbotPage = {
    blocked: null,
    problem: null,
    key: { ready: true },
    conversations: [
      { id: 'c1', title: 'Invoices for November', at: now - 4 * MINUTE, from: 'phone', running: true },
      { id: 'c2', title: 'Trip to Jaipur in January', at: now - 3 * HOUR, from: 'phone', running: false },
      { id: 'c3', title: 'Reply to the school about the form', at: now - DAY, from: 'here', running: false },
    ],
    works: [
      work('w1', 'Move checkout to the new payment form', { state: 'needsYou', at: now - 2 * MINUTE, project: 'storefront', model: 'Claude Opus', thinking: 'high', thread: 't2', ask: { id: 'a1', title: 'Wants to push the branch checkout-form', detail: 'git push -u origin checkout-form', always: 'git push' } }),
      work('w2', 'Fix the invoice export', { state: 'running', at: now - 11 * MINUTE, project: 'storefront', model: 'GPT-5 Codex', thinking: 'medium', thread: 't1', said: 'Running the export tests' }),
      work('w3', 'Compare three hosting plans', { state: 'queued', at: now - 12 * MINUTE, from: 'here', place: 'the cloud', model: 'Sarvam 105B' }),
      work('w4', 'Speed up product search', { at: now - 5 * HOUR, project: 'storefront', model: 'Claude Opus', thread: 't4', said: 'Search answers in 40 ms, from 900 ms before.', pull: { number: 142, state: 'merged' }, fresh: true }),
      work('w5', 'Update the size guide', { state: 'failed', at: now - DAY, project: 'storefront', place: 'STUDIO-PC', model: 'Claude Sonnet', said: 'The tests need a database that is not running there.', fresh: true }),
      work('w6', 'Draft the release notes', { at: now - DAY - HOUR, project: 'docs', model: 'Claude Sonnet', thread: 't5', pull: { number: 87, state: 'open' } }),
    ],
    places: [
      { id: 'here', name: 'This computer', kind: 'here', why: null },
      { id: 'studio', name: 'STUDIO-PC', kind: 'computer', why: 'offline' },
      { id: 'cloud', name: 'Cloud', kind: 'cloud', why: 'not set up yet' },
    ],
    projects: [
      { id: 'p1', name: 'storefront', places: ['here', 'studio'], threads: [{ id: 't1', title: 'Fix the invoice export' }, { id: 't4', title: 'Speed up product search' }] },
      { id: 'p2', name: 'docs', places: ['studio'], threads: [] },
    ],
    models: [
      { seat: 'claude', seatName: 'Claude Code', id: 'opus', name: 'Claude Opus', thinking: ['low', 'medium', 'high'], places: ['here'] },
      { seat: 'claude', seatName: 'Claude Code', id: 'haiku', name: 'Claude Haiku', thinking: [], places: ['here', 'studio'] },
      { seat: 'codex', seatName: 'Codex', id: 'gpt', name: 'GPT-5 Codex', thinking: ['low', 'medium', 'high'], places: ['here', 'studio'] },
    ],
    ...over,
  }
  const facts: KnownFact[] = [
    { id: 'f1', about: 'Riya', text: 'Is your sister, and lives in Pune', at: now - 2 * DAY, from: 'said' },
    { id: 'f2', about: 'Riya', text: 'Has a birthday on 14 January', at: now - 9 * DAY, from: 'seen' },
    { id: 'f3', about: 'You', text: 'Prefer short replies in the morning', at: now - 5 * HOUR, from: 'learned' },
  ]
  const apps: BotApps = {
    problem: null,
    web: { ready: true, why: null },
    apps: [
      { id: 'gmail', name: 'Gmail', connected: true, account: 'asha@example.com' },
      { id: 'github', name: 'GitHub', connected: true, account: 'asha' },
      { id: 'notion', name: 'Notion', connected: false, account: null },
      { id: 'slack', name: 'Slack', connected: false, account: null },
    ],
  }
  const asked: unknown[][] = []
  const note = (name: string) => async (...with_: unknown[]) => void asked.push([name, ...with_])
  const calls: SuperbotCalls = {
    page: async () => page,
    open: async id => (asked.push(['open', id]), id ?? 'new'),
    setHand: note('setHand'),
    answer: note('answer'),
    stop: note('stop'),
    settle: note('settle'),
    memory: async part => (part === 'life' ? facts : []),
    forget: note('forget'),
    apps: async query => ({ ...apps, apps: apps.apps.filter(app => app.name.toLowerCase().includes(query.toLowerCase())) }),
    connect: async app => (asked.push(['connect', app]), 'https://example.com/connect'),
    disconnect: note('disconnect'),
    setSync: note('setSync'),
  }
  const store = createThreadStore(chatStandIn().chat, async () => {})
  return { page, calls, asked, thread: () => store }
}
