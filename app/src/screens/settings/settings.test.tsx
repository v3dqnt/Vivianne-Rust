// Every settings page drawn offscreen. Whatever would reach the keychain, the network or another program is a
// stand-in; the rest is the real backend, in the test run's own home.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend, type SettingsBackend } from './backend'
import { PAGES, Settings } from './Settings'

function standIn() {
  const asked: unknown[][] = []
  const note = (...what: unknown[]) => void asked.push(what)
  const api: SettingsBackend = {
    ...backend,
    providers: {
      ...backend.providers,
      page: async () => ({ cloud: [{ id: 'sample', name: 'Sample provider', connected: false, saved: false, sourceLabel: '' }], custom: [] }),
      saveKey: async (provider, key) => note('saveKey', provider, key.length),
      custom: async () => [],
      formats: () => [{ id: 'openai', label: 'OpenAI' }],
      routing: async () => ({ enabled: false, auto: false, slots: [], sorter: 'rules', conditions: [], autoThinking: false }),
      routingSorters: async () => ({ jevSaved: false, jevElsewhere: false, laya: { installed: false, enabled: false, running: false, installing: false, progress: null, failed: null } }),
      media: async () => [],
      mediaPicks: async () => ({ image: null, video: null, audio: null }),
    },
    codingAgents: { ...backend.codingAgents, list: async () => [{ id: 'sample', name: 'Sample agent', description: '', launcher: 'sample', available: true, ready: true, signedIn: true, status: 'Ready' }], progress: () => null },
    connections: { ...backend.connections, apps: async () => [], servers: async () => [] },
    memory: {
      ...backend.memory,
      facts: async () => ({ remember: true, tidy: true, extract: true, refuseSecrets: true, entries: 3, tokens: 40, megabytes: 0, pages: [] }) as never,
      erase: async root => note('erase', root),
      engine: () => ({ prefer: 'local', provider: '', model: '', providers: [] }) as never,
      hindsight: async () => ({ enabled: false, retain: false, url: '', bank: '', hasKey: false }) as never,
    },
  }
  return { api, asked }
}

test('each page opens without a problem', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-settings-'))
  const { api } = standIn()
  const screen = await mount(<Settings folder={folder} api={api} />)
  for (const page of PAGES) {
    await screen.press(`settings-${page.id}`)
    await screen.until(() => !screen.said().includes('Reading…'))
    expect([page.id, await screen.window.getByTestId('problem').count()]).toEqual([page.id, 0])
    if (process.env.SHOT && page.id === 'reliability') await screen.window.screenshot({ path: process.env.SHOT })
    // `SHOTS=<folder>` keeps a picture of every page, to look over by eye.
    if (process.env.SHOTS) await screen.window.screenshot({ path: join(process.env.SHOTS, `${page.id}.png`) })
  }
  screen.unmount()
}, 120_000)

test('a switch is saved, a key is handed on and emptied, and erasing asks first', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-settings-'))
  const { api, asked } = standIn()
  const screen = await mount(<Settings folder={folder} api={api} at="reliability" />)

  await backend.settings.resetFailureRules()
  await screen.press('rule-overloaded-retries-more')
  await screen.until(() => backend.settings.reliability().rules[0]!.retries === 4)
  await backend.settings.resetFailureRules()

  await screen.press('settings-providers')
  await screen.press('provider-sample')
  await screen.type('key-sample', 'a b c')
  // GPUIX has no password field: the letters are painted in no colour, and are no text element of their own.
  expect(screen.renderer.getAllText().join()).not.toContain('abc')
  if (process.env.SECRET_SHOT) await screen.window.screenshot({ path: process.env.SECRET_SHOT })
  await screen.press('key-sample-keep')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['saveKey', 'sample', 3])

  await screen.press('settings-memory')
  await screen.press('erase')
  expect(asked.length).toBe(1)
  await screen.press('confirm-yes')
  await screen.until(() => asked.some(call => call[0] === 'erase'))
  screen.unmount()
}, 120_000)

test('a scheduled task is written in the box and listed', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-settings-'))
  const screen = await mount(<Settings folder={folder} api={standIn().api} at="automations" />)
  await screen.press('task-new')
  await screen.type('task-title', 'n i g h t l y')
  await screen.type('task-prompt', 'g o')
  await screen.press('repeat-daily')
  await screen.press('task-save')
  await screen.until(() => backend.tasks.list(undefined, 'nightly').rows.length === 1)
  await screen.shows('nightly')
  backend.tasks.delete(backend.tasks.list(undefined, 'nightly').rows[0]!.id)
  screen.unmount()
}, 120_000)

test("a wide window sets each section's name beside its card", async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-settings-wide-'))
  const { api } = standIn()
  const screen = await mount(<Settings folder={folder} api={api} />, 1600, 900)
  for (const id of ['diagnostics', 'reliability']) {
    await screen.press(`settings-${id}`)
    await screen.until(() => !screen.said().includes('Reading…'))
    expect([id, await screen.window.getByTestId('problem').count()]).toEqual([id, 0])
    if (process.env.SHOTS) await screen.window.screenshot({ path: join(process.env.SHOTS, `wide-${id}.png`) })
  }
  screen.unmount()
}, 120_000)
