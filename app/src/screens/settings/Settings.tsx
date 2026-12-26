// Settings: a search and the pages under their sections, which the window puts in its sidebar, and beside them where
// you are, what the page is for, and the page. Every change is saved as it is made.
import { memo, useMemo, useState, type ComponentType, type ReactNode } from 'react'
import { Button, Dialog, DialogBackdrop, DialogPopup, DialogPortal, motion, useWindowSize } from '@gpuix/react'
import { IconButton } from '../../ui/button'
import { Appear } from '../../ui/motion'
import { useOverlay } from '../../ui/overlays'
import { floating } from '../../ui/raised'
import { Field } from '../../ui/field'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { ListGap, Split } from './Group'
import { backend, type PageProps, type SettingsBackend } from './backend'
import { AccountPage } from './pages/Account'
import { AppearancePage } from './pages/Appearance'
import { AutomationsPage } from './pages/Automations'
import { ComputerPage } from './pages/Computer'
import { AdvisorsPage } from './pages/Advisors'
import { ConnectionsPage } from './pages/Connections'
import { DiagnosticsPage } from './pages/Diagnostics'
import { LayoutPage } from './pages/Layout'
import { ModsPage, SkillsPage, VaultPage } from './pages/Library'
import { LocalPage } from './pages/Local'
import { MachinesPage } from './pages/Machines'
import { DevicesPage } from './pages/Devices'
import { MemoryPage } from './pages/Memory'
import { ProvidersPage } from './pages/Providers'
import { ReliabilityPage } from './pages/Reliability'
import { SourceControlPage } from './pages/SourceControl'
import { ComponentsPage, UpdatesPage } from './pages/Upkeep'
import { WebPage } from './pages/Web'
import { fill } from '../../ui/layout'

export interface SettingsPage {
  id: string
  title: string
  icon: IconName
  /** The label this page and its neighbours sit under; the first pages have none. */
  section?: 'Agents' | 'Tools' | 'App'
  about: string
  /** A page that needs more room across than the usual column, such as a grid of cards. */
  broad?: boolean
  page: ComponentType<PageProps>
}

/** Pages that are built but not offered yet. Take an id out of this list to bring its page back. */
const NOT_YET = new Set(['local', 'mods', 'vault'])

export const PAGES: SettingsPage[] = [
  { id: 'account', title: 'Account', icon: 'user', page: AccountPage, about: 'Your name and pictures.' },
  { id: 'devices', title: 'Phone & devices', icon: 'phone', page: DevicesPage, about: 'Your phone, and the computers signed in to your account.' },
  { id: 'appearance', title: 'Appearance', icon: 'palette', page: AppearancePage, about: 'How Vivianne looks and reads.' },
  { id: 'layout', title: 'Layout & shortcuts', icon: 'dashboard', page: LayoutPage, about: 'Where things sit, and the keys for them.' },
  { id: 'providers', title: 'Providers', icon: 'explore', section: 'Agents', page: ProvidersPage, about: 'Where models come from, and their keys.' },
  { id: 'local', title: 'Local models', icon: 'frame', section: 'Agents', page: LocalPage, about: 'Run models on this computer instead of a provider.' },
  { id: 'reliability', title: 'Reliability', icon: 'heart', section: 'Agents', page: ReliabilityPage, about: 'How much new conversations ask, and what happens when a model fails.' },
  { id: 'advisors', title: 'Advisor & council', icon: 'pair', section: 'Agents', page: AdvisorsPage, about: 'Second opinions from a stronger model or a panel.' },
  { id: 'memory', title: 'Memory', icon: 'bookOpen', section: 'Agents', page: MemoryPage, about: 'What is kept between conversations.' },
  { id: 'skills', title: 'Skills', icon: 'star', section: 'Agents', page: SkillsPage, about: 'Instructions the agent loads when needed.' },
  { id: 'automations', title: 'Automations', icon: 'calendar', section: 'Agents', page: AutomationsPage, about: 'Prompts that run on a schedule.' },
  { id: 'computer', title: 'Computer use', icon: 'bot', section: 'Tools', page: ComputerPage, about: 'Let the agent use desktop apps.' },
  { id: 'web', title: 'Web & browser', icon: 'search', section: 'Tools', page: WebPage, about: 'How the agent searches and browses.' },
  { id: 'connections', title: 'Connections', icon: 'network', section: 'Tools', broad: true, page: ConnectionsPage, about: 'Apps and servers the agent can use.' },
  { id: 'source-control', title: 'Source control', icon: 'git', section: 'Tools', page: SourceControlPage, about: 'Commits, pull requests and reviews.' },
  { id: 'mods', title: 'Mods & tools', icon: 'asterisk', section: 'Tools', page: ModsPage, about: 'Instructions and tools for the agent.' },
  { id: 'vault', title: 'Vault', icon: 'eye', section: 'Tools', page: VaultPage, about: 'Secrets, kept out of conversations.' },
  { id: 'machines', title: 'Machines', icon: 'terminal', section: 'Tools', page: MachinesPage, about: 'Other computers you reach over SSH.' },
  { id: 'diagnostics', title: 'Diagnostics', icon: 'info', section: 'App', page: DiagnosticsPage, about: 'What is recorded, and how to report a problem.' },
  { id: 'components', title: 'Components', icon: 'folderOpen', section: 'App', page: ComponentsPage, about: 'Optional pieces. Install what you use.' },
  { id: 'updates', title: 'Updates', icon: 'bell', section: 'App', page: UpdatesPage, about: 'Keep Vivianne current.' },
].filter(page => !NOT_YET.has(page.id))

/** From this much room across, a card's name sits beside it; below it, over it. */
const ROOMY = 760

/** Which page is shown, and what the search has narrowed the list to. Kept by the window, so the list in the sidebar
 * and the page beside it agree. */
export function useSettingsPages(at = 'account') {
  const [picked, pick] = useState(at)
  const [wanted, setWanted] = useState('')
  const found = PAGES.filter(page => `${page.title} ${page.about}`.toLowerCase().includes(wanted.trim().toLowerCase()))
  const shown = found.find(page => page.id === picked) ?? found[0] ?? PAGES.find(page => page.id === picked) ?? PAGES[0]!
  return { pick, wanted, setWanted, found, shown }
}

export type SettingsPages = ReturnType<typeof useSettingsPages>

/** One page's entry in the list. Memoised, and given the stable picker rather than a fresh closure, so a resize or a
 * keystroke in the search does not draw every entry again. */
const Entry = memo(function Entry({ page, on, onPick }: { page: SettingsPage; on: boolean; onPick: (id: string) => void }) {
  const { colors, scale, reducedMotion } = useLook()
  return (
    <Button
      testId={`settings-${page.id}`}
      aria-label={page.title}
      aria-selected={on}
      onClick={() => onPick(page.id)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', position: 'relative', gap: 8 * scale, flexShrink: 0, height: 26 * scale, paddingLeft: 8, paddingRight: 8, borderRadius: radius.control, cursor: 'pointer', backgroundColor: 'transparent', hover: { backgroundColor: on ? 'transparent' : colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      {/* The picked fill fades in and out, so changing page reads as the mark moving across. */}
      <motion.div
        initial={false}
        animate={{ opacity: on ? 1 : 0 }}
        transition={reducedMotion ? { duration: 0 } : { duration: 0.18, ease: [0.23, 1, 0.32, 1] }}
        style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius.control, backgroundColor: colors.surface3, pointerEvents: 'none' }}
      />
      <Icon name={page.icon} color={on ? colors.accentText : colors.inkSubtle} size={14 * scale} />
      <text style={{ color: on ? colors.ink : colors.inkMuted, fontSize: 14 * scale, fontWeight: 400, letterSpacing: -0.14, whiteSpace: 'nowrap' }}>{page.title}</text>
    </Button>
  )
})

/** The search and the pages, under their sections. Fills the column it is put in. */
export function SettingsNav({ pages }: { pages: SettingsPages }) {
  const { found, shown } = pages
  return (
    <div role="navigation" aria-label="Settings pages" style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 8 }}>
      <Field testId="settings-search" label="Search settings" placeholder="Search…" value={pages.wanted} onChange={pages.setWanted} />
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', gap: 2 }}>
        {found.map((page, index) => (
          <div key={page.id} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4 }}>
            {page.section && page.section !== found[index - 1]?.section && (
              <div style={{ display: 'flex', paddingLeft: 10, paddingTop: 10 }}><Text size="xs" tone="subtle" weight={500}>{page.section}</Text></div>
            )}
            <Entry page={page} on={page.id === shown.id} onPick={pages.pick} />
          </div>
        ))}
        {found.length === 0 && <div style={{ display: 'flex', paddingLeft: 10 }}><Text tone="subtle">No page by that name.</Text></div>}
      </div>
    </div>
  )
}

/** The page in the middle of its room, headed by its name and what it is for. `start` and `end` go at the ends of the
 * strip over it, which is the window's title bar while Settings is open. */
export function SettingsView({ folder, api = backend, pages, start, end, drag, boxed }: { folder: string; api?: SettingsBackend; pages: SettingsPages; start?: ReactNode; end?: ReactNode; drag?: (title: ReactNode) => ReactNode; boxed?: boolean }) {
  const { colors, scale } = useLook()
  const { shown } = pages
  const Page = shown.page
  const empty = <div style={{ display: 'flex', flexGrow: 1, height: '100%' }} />
  // The room beside the list: the window's, or the box's when Settings is over the window.
  const window = useWindowSize()
  const split = (boxed ? Math.min(1120, Math.round(window.width * 0.88)) : window.width) - 220 >= ROOMY
  // The page is built once per change of layout or page, so a resize that keeps the same layout does not draw it again.
  const body = useMemo(() => <Split.Provider value={split}><ListGap.Provider value={32}><Page api={api} folder={folder} /></ListGap.Provider></Split.Provider>, [split, Page, api, folder])
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, backgroundColor: colors.canvas, ...(boxed ? { borderTopRightRadius: 20, borderBottomRightRadius: 20 } : {}) }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 40, flexShrink: 0, paddingLeft: 12, paddingRight: end ? 4 : 12 }}>
        {start}
        {drag ? drag(empty) : empty}
        {end}
      </div>
      <div testId="settings-room" key={shown.id} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', ...fill }}>
        {/* A virtual list draws only the blocks in view: a long page costs the same as a short one. */}
        <div testId="settings-column" style={{ display: 'flex', flexDirection: 'column', width: '100%', maxWidth: shown.broad ? 1000 : split ? 960 : 720, minWidth: 0, ...fill }}>
        <virtual-list estimatedItemHeight={140} style={{ ...fill, paddingLeft: 32, paddingRight: 32, paddingBottom: 40, scrollbarColor: colors.hairlineStrong }}>
          {/* Centred by the text itself: a box shrunk to its words measures them a letter to a line. */}
          <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', gap: 6, paddingBottom: 32 }}>
            <text testId="settings-title" style={{ width: '100%', color: colors.ink, fontSize: 22 * scale, fontWeight: 500 }}>{shown.title}</text>
            <text testId="settings-about" style={{ width: '100%', color: colors.inkSubtle, fontSize: 13 * scale, lineHeight: 19 * scale }}>{shown.about}</text>
          </div>
          {body}
        </virtual-list>
        </div>
      </div>
    </div>
  )
}

/** The list and the page side by side, on their own: how the tests draw Settings. */
export function Settings({ folder, api = backend, at = 'account' }: { folder: string; api?: SettingsBackend; at?: string }) {
  const { colors } = useLook()
  const pages = useSettingsPages(at)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: 220, flexShrink: 0, padding: 12, backgroundColor: colors.sidebar }}>
        <SettingsNav pages={pages} />
      </div>
      <SettingsView folder={folder} api={api} pages={pages} />
    </div>
  )
}

/** Settings as a box over the window: the list on the left, the page on the right. Escape, a press outside it or its
 * close button put it away. */
export function SettingsDialog({ folder, api = backend, at = 'account', onClose }: { folder: string; api?: SettingsBackend; at?: string; onClose: () => void }) {
  const { colors, dark, font } = useLook()
  const pages = useSettingsPages(at)
  const window = useWindowSize()
  useOverlay()
  return (
    <Dialog open onOpenChange={open => !open && onClose()}>
      <DialogPortal>
        <Appear as="box" style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: '100%' }}>
          <DialogBackdrop style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: '100%', backgroundColor: '#0000008c' }} />
        </Appear>
        <Appear as="box" from={8}>
          <DialogPopup
            testId="settings-dialog"
            aria-label="Settings"
            style={{ display: 'flex', flexDirection: 'row', width: Math.min(1120, Math.round(window.width * 0.88)), height: Math.min(800, Math.round(window.height * 0.88)), overflow: 'hidden', borderRadius: 20, backgroundColor: colors.canvas, boxShadow: floating(dark), fontFamily: font }}
          >
            <div style={{ display: 'flex', flexDirection: 'column', width: 220, flexShrink: 0, gap: 10, padding: 12, backgroundColor: colors.sidebar, borderTopLeftRadius: 20, borderBottomLeftRadius: 20 }}>
              <div style={{ display: 'flex', paddingLeft: 10, paddingTop: 6, paddingBottom: 2 }}>
                <Text size="base" weight={500}>Settings</Text>
              </div>
              <SettingsNav pages={pages} />
            </div>
            <SettingsView folder={folder} api={api} pages={pages} boxed end={<IconButton testId="settings-close" icon="close" label="Close Settings" onPress={onClose} />} />
          </DialogPopup>
        </Appear>
      </DialogPortal>
    </Dialog>
  )
}
