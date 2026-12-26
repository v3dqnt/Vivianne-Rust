// Pictures of the Phone & devices page over stand-ins, for design review. Skipped unless VIV_SHOTS names a folder.
import { test } from 'bun:test'
import { join } from 'node:path'
import type { DevicesPage } from '../../bridge'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

const out = process.env.VIV_SHOTS
const now = Date.now()
const full: DevicesPage = {
  account: 'Asha',
  computer: { name: 'ASHA-LAPTOP', works: true, state: 'online', doing: 'Fix the invoice export' },
  sync: { on: true, last: now - 90_000, problem: null },
  phones: [{ id: 'p1', name: 'Galaxy M34', since: now - 2 * 86_400_000, allowed: true, wants: null }, { id: 'p2', name: 'Pixel 9', since: now - 4 * 60_000, allowed: false, wants: 'Fix the login page' }],
  others: [
    { id: 'a', name: 'STUDIO-PC', cloud: false, live: true, seen: now },
    { id: 'b', name: 'OLD-DESKTOP', cloud: false, live: false, seen: now - 3 * 3_600_000 },
    { id: 'c', name: 'Cloud', cloud: true, live: false, seen: now - 5 * 86_400_000 },
  ],
}
const bare: DevicesPage = { ...full, computer: { ...full.computer, works: false, doing: null }, sync: { on: false, last: null, problem: null }, phones: [], others: [] }

for (const [name, page, width] of [['full', full, 1180], ['bare', bare, 1180], ['narrow', full, 760]] as const) {
  test.skipIf(!out)(`Phone & devices, ${name}`, async () => {
    const account = { user: 'u', shown: 'Asha', waiting: null, signInHost: null }
    const api = {
      ...backend,
      explore: () => ({ run: async () => ({ account, problem: null }) }),
      devices: { page: async () => page, setWorks: async () => {}, setSync: async () => {}, syncNow: async () => '', remove: async () => {}, allow: async () => {} },
    } as unknown as typeof backend
    const screen = await mount(<Settings folder={process.cwd()} api={api} at="devices" />, width, 820)
    await screen.shows('This computer')
    await Bun.sleep(500)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `devices-${name}.png`) })
    screen.unmount()
  }, 90_000)
}
