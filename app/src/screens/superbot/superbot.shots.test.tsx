// Pictures of the Superbot page over a made-up account, for design review. Skipped unless VIV_SHOTS names a folder.
import { afterAll, beforeAll, test } from 'bun:test'
import { join } from 'node:path'
import { settings, type SuperbotPage } from '../../bridge'
import { mount } from '../../ui/harness'
import { standIn } from './standIn'
import { Superbot, type SuperbotTab } from './Superbot'

const out = process.env.VIV_SHOTS
/** VIV_LIGHT=1 draws them light. The home is the test's own, so nobody's settings change. */
const light = !!process.env.VIV_LIGHT
const before = out && light ? settings.appearance() : null
beforeAll(() => void (before && settings.setAppearance({ ...before, mode: 'light' })))
afterAll(() => void (before && settings.setAppearance(before)))
const shots: [string, SuperbotTab, Partial<SuperbotPage>, string?][] = [
  ['chat', 'chat', {}],
  ['models', 'chat', {}, 'hand-model'],
  ['place', 'chat', {}, 'hand-place'],
  ['activity', 'activity', {}],
  ['needs', 'needs', {}],
  ['memory', 'memory', {}],
  ['apps', 'apps', {}],
  ['empty', 'activity', { works: [] }],
  ['sync-off', 'chat', { blocked: 'syncOff' }],
  ['no-key', 'chat', { key: { ready: false, why: 'Add a Sarvam key on your phone or in Settings. It is shared with your other devices.' } }],
]

for (const [name, tab, over, press] of shots) {
  test.skipIf(!out)(`Superbot, ${name}`, async () => {
    const fake = standIn(over)
    const screen = await mount(<Superbot calls={fake.calls} thread={fake.thread} onOpenThread={() => {}} tab={tab} />, 1180, 820)
    await screen.shows('Superbot')
    await Bun.sleep(400)
    if (press) await screen.press(press)
    await Bun.sleep(500)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `superbot-${name}${light ? '-light' : ''}.png`) })
    screen.unmount()
  }, 60_000)
}
