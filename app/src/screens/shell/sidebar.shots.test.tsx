// Pictures of the sidebar for design review: the three ways the project's banner could sit in it. Skipped unless
// VIV_SHOTS names a folder to write them to (and holds banner-sample.png).
import { test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { ReactNode } from 'react'
import type { Sidebar as SidebarData } from '../../bridge'
import { mount } from '../../ui/harness'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { createSession } from './session'
import { Sidebar } from './Sidebar'
import { useShell } from './useShell'

const out = process.env.VIV_SHOTS
const picture = out ? join(out, 'banner-sample.png') : ''

const data = (banner: string | null): SidebarData => ({
  name: 'Vivianne.rs',
  workspace: 'C:\\Users\\v3dqn\\Work\\0901\\Vivianne.rs',
  hue: 0.5,
  banner,
  moreOpen: null,
  folders: [],
  open: [
    { id: 't1', title: 'Fix the linker error on Windows', running: true, open: true },
    { id: 't2', title: 'Plan the metering ledger', running: false, open: true },
    { id: 't3', title: 'Redesign the Your work page', running: false, open: true },
  ],
  saved: [
    { id: 't4', title: 'Voice dictation spike', running: false, open: false },
    { id: 't5', title: 'Tune the lab on a weaker model', running: false, open: false },
  ],
})

function One({ banner }: { banner: string | null }) {
  const fake = data(banner)
  const session = createSession(mkdtempSync(join(tmpdir(), 'viv-shot-')))
  const shell = { ...useShell(session, { name: 'thread', id: 't2' }), sidebar: fake, page: { name: 'thread', id: 't2' } as const }
  return <Sidebar shell={shell} onLeft onCollapse={() => {}} onSettings={() => {}} members={[]} pickPicture={async () => null} pickFolder={async () => null} />
}

function Label({ children }: { children: string }) {
  return (
    <div style={{ display: 'flex', paddingLeft: 12, paddingTop: 8, flexShrink: 0 }}>
      <Text size="xs" tone="subtle">{children}</Text>
    </div>
  )
}

function Column({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: 272, height: '100%' }}>
      <Label>{label}</Label>
      <div style={{ display: 'flex', flexGrow: 1, minHeight: 0 }}>{children}</div>
    </div>
  )
}

/** Option 3: the sidebar stays plain, and the project's own page carries the banner. */
function Page() {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, padding: 12, gap: 14 }}>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'flex-end', position: 'relative', height: 120, borderRadius: radius.surface, overflow: 'hidden', background: { type: 'linear-gradient', angle: 135, stops: [{ color: 'hsl(180, 14%, 27%)', position: 0 }, { color: 'hsl(230, 14%, 13%)', position: 1 }] } }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, padding: 14, background: { type: 'linear-gradient', angle: 180, stops: [{ color: '#00000000', position: 0 }, { color: '#000000aa', position: 1 }] } }}>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 40, height: 40, borderRadius: radius.control, backgroundColor: colors.surface3 }}>
            <Text weight={600}>V</Text>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            <text style={{ color: '#fffffff2', fontSize: 20, fontWeight: 600 }}>Vivianne.rs</text>
            <text style={{ color: '#ffffffb3', fontSize: 12 }}>~\Work\0901\Vivianne.rs</text>
          </div>
        </div>
      </div>
      <Text tone="subtle">Your work: the project's page, with its banner.</Text>
      <Icon name="chatBubble" color={colors.inkSubtle} />
    </div>
  )
}

function Shot({ which }: { which: 1 | 2 | 3 }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', width: '100%', height: '100%', backgroundColor: colors.canvas }}>
      {which === 1 && (
        <>
          <Column label="1  no picture: muted default"><One banner={null} /></Column>
          <Column label="1  with a picture"><One banner={picture} /></Column>
        </>
      )}
      {which === 2 && (
        <>
          <Column label="2  no picture: plain"><One banner={null} /></Column>
          <Column label="2  with a picture"><One banner={picture} /></Column>
        </>
      )}
      {which === 3 && (
        <>
          <Column label="3  sidebar plain"><One banner={null} /></Column>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
            <Label>3  the project's page carries it</Label>
            <Page />
          </div>
        </>
      )}
    </div>
  )
}

for (const which of [1, 2, 3] as const) {
  test.skipIf(!out)(`the banner, option ${which}`, async () => {
    const screen = await mount(<Shot which={which} />, which === 3 ? 900 : 600, 640)
    await Bun.sleep(700)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `banner-option-${which}.png`) })
    screen.unmount()
  }, 60_000)
}
