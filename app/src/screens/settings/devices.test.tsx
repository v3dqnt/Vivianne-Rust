// A phone that is not allowed yet, and the mode new conversations start in, over stand-ins.
import { expect, test } from 'bun:test'
import { join } from 'node:path'
import type { DevicesPage } from '../../bridge'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { phoneSays } from './pages/Devices'
import { Settings } from './Settings'

const account = { user: 'u', shown: 'Asha', waiting: null, signInHost: null }
const out = process.env.VIV_SHOTS

test('a new phone is allowed here, and only then', async () => {
  const phone = { id: 'p', name: 'Pixel 9', since: Date.now(), allowed: false, wants: 'Fix the login page' as string | null }
  const page: DevicesPage = { account: 'Asha', computer: { name: 'PC', works: true, state: 'online', doing: null }, sync: { on: true, last: null, problem: null }, phones: [phone], others: [] }
  const allowed: string[] = []
  const api = {
    ...backend,
    explore: () => ({ run: async () => ({ account, problem: null }) }),
    devices: { ...backend.devices, page: async () => structuredClone(page), allow: async (id: string) => { allowed.push(id); page.phones = [{ ...phone, allowed: true, wants: null }] } },
  } as unknown as typeof backend
  const screen = await mount(<Settings folder={process.cwd()} api={api} at="devices" />, 1180, 820)
  await screen.shows('Wants to start “Fix the login page”')
  await screen.press('allow-p')
  await screen.until(() => allowed.length === 1)
  await screen.shows('Online. Send it work from your phone.')
  expect(allowed).toEqual(['p'])
  expect(await screen.there('allow-p')).toBe(false)
  screen.unmount()
}, 60_000)

test('a phone says when it signed in, and what to be careful about', () => {
  const base = { id: 'p', name: 'x', since: Date.now(), wants: null }
  expect(phoneSays({ ...base, allowed: true })).toBe('Signed in just now')
  expect(phoneSays({ ...base, allowed: false })).toBe('Cannot start work here yet. Signed in just now. Allow it only if it is yours.')
})

test('the mode new conversations start in is picked', async () => {
  const picked: string[] = []
  const api = { ...backend, settings: { ...backend.settings, reliability: () => ({ ...backend.settings.reliability(), startMode: picked.at(-1) ?? 'auto' }), setStartMode: async (mode: string) => void picked.push(mode) } } as unknown as typeof backend
  const screen = await mount(<Settings folder={process.cwd()} api={api} at="reliability" />, 1180, 2600)
  await screen.shows('It works without asking')
  if (out) await screen.window.screenshot({ path: join(out, 'start-mode.png') })
  await screen.press('start-mode-ask')
  await screen.shows('You approve each change and command.')
  expect(picked).toEqual(['ask'])
  screen.unmount()
}, 60_000)
