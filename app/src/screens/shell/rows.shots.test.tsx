// Pictures of the sidebar's thread rows in each state, for design review. Skipped unless VIV_SHOTS names a folder.
import { test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { settings, type Sidebar as SidebarData } from '../../bridge'
import { mount } from '../../ui/harness'
import { createSession } from './session'
import { Sidebar } from './Sidebar'
import { useShell } from './useShell'

const out = process.env.VIV_SHOTS
const row = { running: false, open: true }
const fake: SidebarData = {
  name: 'storefront', workspace: 'C:\\Work\\storefront', hue: 0.5, banner: null, moreOpen: null, folders: [],
  open: [
    { ...row, id: 't1', title: 'Fix the invoice export', running: true, by: 'superbot', standing: 'working' },
    { ...row, id: 't2', title: 'Move checkout to the new payment form', by: 'superbot', standing: 'needsYou' },
    { ...row, id: 't3', title: 'New thread', by: 'you', standing: 'idle' },
  ],
  saved: [
    { ...row, open: false, id: 't4', title: 'Speed up product search', by: 'superbot', standing: 'settled', pull: { number: 142, state: 'merged' } },
    { ...row, open: false, id: 't5', title: 'Tidy the release notes', by: 'automation', standing: 'idle' },
    { ...row, open: false, id: 't6', title: 'Plan the holiday sale page with a very long title that is cut', by: 'you', standing: 'settled', pull: { number: 1139, state: 'merged' } },
    { ...row, open: false, id: 't7', title: 'Check why the nightly backup is slow', by: 'superbot', standing: 'idle' },
  ],
}

function One() {
  const shell = { ...useShell(createSession(mkdtempSync(join(tmpdir(), 'viv-shot-'))), { name: 'thread', id: 't3' }), sidebar: fake, page: { name: 'thread', id: 't3' } as const }
  return <Sidebar shell={shell} onLeft onCollapse={() => {}} onSettings={() => {}} members={[]} pickPicture={async () => null} pickFolder={async () => null} />
}

for (const dark of [true, false]) {
  test.skipIf(!out)(`thread rows, ${dark ? 'dark' : 'light'}`, async () => {
    // The home is the test's own, so nobody's settings change.
    const before = settings.appearance()
    settings.setAppearance({ ...before, mode: dark ? 'dark' : 'light' })
    const screen = await mount(<One />, 272, 760)
    await Bun.sleep(700)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `rows-${dark ? 'dark' : 'light'}.png`) })
    screen.unmount()
    settings.setAppearance(before)
  }, 60_000)
}
