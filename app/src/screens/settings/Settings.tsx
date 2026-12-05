// Settings: a search and the pages under their sections, which the window puts in its sidebar, and beside them where
// you are, what the page is for, and the page. Every change is saved as it is made.
import { useState, type ComponentType, type ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Field } from '../../ui/field'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { backend, type PageProps, type SettingsBackend } from './backend'
import { AccountPage } from './pages/Account'
import { AppearancePage } from './pages/Appearance'
import { AutomationsPage } from './pages/Automations'
import { CharactersPage } from './pages/Characters'
import { ComputerPage } from './pages/Computer'
import { ConnectionsPage } from './pages/Connections'
import { DiagnosticsPage } from './pages/Diagnostics'
import { LayoutPage } from './pages/Layout'
import { ModsPage, SkillsPage, VaultPage } from './pages/Library'
import { LocalPage } from './pages/Local'
import { MachinesPage } from './pages/Machines'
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
  page: ComponentType<PageProps>
}

export const PAGES: SettingsPage[] = [
  { id: 'account', title: 'Account', icon: 'user', page: AccountPage, about: 'You. Usage, plans and spend are on the Usage page, beside Settings in the sidebar.' },
  { id: 'appearance', title: 'Appearance', icon: 'palette', page: AppearancePage, about: 'How Vivianne looks and reads.' },
  { id: 'characters', title: 'Characters', icon: 'pair', page: CharactersPage, about: 'The little people that can stand for your agents. Pick an animation to see them all do it.' },
  { id: 'layout', title: 'Layout & shortcuts', icon: 'dashboard', page: LayoutPage, about: 'Where things sit, and the keys that drive them.' },
  { id: 'providers', title: 'Providers', icon: 'explore', section: 'Agents', page: ProvidersPage, about: 'Where the models come from, and the keys that unlock them.' },
  { id: 'local', title: 'Local models', icon: 'frame', section: 'Agents', page: LocalPage, about: 'Run models on this computer instead of a provider.' },
  { id: 'reliability', title: 'Reliability', icon: 'heart', section: 'Agents', page: ReliabilityPage, about: 'What happens when a model fails, and how far one run may go.' },
  { id: 'memory', title: 'Memory', icon: 'bookOpen', section: 'Agents', page: MemoryPage, about: 'What Vivianne keeps between conversations.' },
  { id: 'skills', title: 'Skills', icon: 'star', section: 'Agents', page: SkillsPage, about: 'Folders of instructions the agent can load when a task calls for them.' },
  { id: 'automations', title: 'Automations', icon: 'calendar', section: 'Agents', page: AutomationsPage, about: 'Prompts that run on their own. Ask the agent to make one, for example: "every weekday at 9, summarise what changed in this repo".' },
  { id: 'computer', title: 'Computer use', icon: 'bot', section: 'Tools', page: ComputerPage, about: "Let the agent see and operate desktop apps. It reads each app's accessibility tree, not pixels, and works in the background without moving your mouse." },
  { id: 'web', title: 'Web & browser', icon: 'search', section: 'Tools', page: WebPage, about: 'How the agent searches the web and drives a browser.' },
  { id: 'connections', title: 'Connections', icon: 'network', section: 'Tools', page: ConnectionsPage, about: 'Apps the agent can use on your behalf, and the servers that give it tools.' },
  { id: 'source-control', title: 'Source control', icon: 'git', section: 'Tools', page: SourceControlPage, about: 'Version control, code hosts, and how commits and pull requests are made.' },
  { id: 'mods', title: 'Mods & tools', icon: 'asterisk', section: 'Tools', page: ModsPage, about: 'Instructions that shape the agent, and the tools it can use.' },
  { id: 'vault', title: 'Vault', icon: 'eye', section: 'Tools', page: VaultPage, about: 'Saved logins and secrets, kept out of the conversation.' },
  { id: 'machines', title: 'Machines', icon: 'terminal', section: 'Tools', page: MachinesPage, about: 'Other computers you reach over SSH. Each runs its own Vivianne server, so its work keeps going when this app is closed or the network drops. Sign-in, host keys and jump hosts stay with OpenSSH and your ~/.ssh/config.' },
  { id: 'diagnostics', title: 'Diagnostics', icon: 'info', section: 'App', page: DiagnosticsPage, about: 'What Vivianne records about itself, and how to report a problem.' },
  { id: 'components', title: 'Components', icon: 'folderOpen', section: 'App', page: ComponentsPage, about: 'Optional pieces that add abilities. Install only what you use.' },
  { id: 'updates', title: 'Updates', icon: 'bell', section: 'App', page: UpdatesPage, about: 'Keep Vivianne current.' },
]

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

function Entry({ page, on, onPress }: { page: SettingsPage; on: boolean; onPress: () => void }) {
  const { colors, scale } = useLook()
  return (
    <Button
      testId={`settings-${page.id}`}
      aria-label={page.title}
      aria-selected={on}
      onClick={onPress}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, flexShrink: 0, height: 28 * scale, paddingLeft: 10, paddingRight: 10, borderRadius: radius.control, cursor: 'pointer', backgroundColor: on ? colors.surface2 : 'transparent', hover: { backgroundColor: on ? colors.surface2 : `${colors.surface2}80` }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
    >
      <Icon name={page.icon} color={on ? colors.ink : colors.inkSubtle} size={14 * scale} />
      <text style={{ color: on ? colors.ink : colors.inkMuted, fontSize: 14 * scale, fontWeight: on ? 500 : 400, whiteSpace: 'nowrap' }}>{page.title}</text>
    </Button>
  )
}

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
              <div style={{ display: 'flex', paddingLeft: 10, paddingTop: 10 }}><Text size="xs" tone="subtle" weight={600}>{page.section}</Text></div>
            )}
            <Entry page={page} on={page.id === shown.id} onPress={() => pages.pick(page.id)} />
          </div>
        ))}
        {found.length === 0 && <div style={{ display: 'flex', paddingLeft: 10 }}><Text tone="subtle">No page by that name.</Text></div>}
      </div>
    </div>
  )
}

/** Where you are, what the page is for, and the page. `start` and `end` go at the ends of its top line, which is the
 * window's title bar while Settings is open. */
export function SettingsView({ folder, api = backend, pages, start, end, drag }: { folder: string; api?: SettingsBackend; pages: SettingsPages; start?: ReactNode; end?: ReactNode; drag?: (title: ReactNode) => ReactNode }) {
  const { colors } = useLook()
  const { shown } = pages
  const Page = shown.page
  const title = (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
      <Text size="base" tone="muted">Settings</Text>
      <Text size="base" tone="subtle">/</Text>
      <Text testId="settings-title" size="base" weight={600}>{shown.title}</Text>
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, backgroundColor: colors.canvas }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 48, flexShrink: 0, paddingLeft: start ? 12 : 24, paddingRight: end ? 4 : 24, borderBottomWidth: 1, borderColor: colors.hairline }}>
        {start}
        {drag ? drag(title) : <div style={{ display: 'flex', flexGrow: 1 }}>{title}</div>}
        {end}
      </div>
      <div key={shown.id} style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll' }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: 860, minWidth: 0, gap: 28, paddingLeft: 32, paddingRight: 32, paddingTop: 20, paddingBottom: 32 }}>
          <div style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, maxWidth: 640 }}>
            <Text testId="settings-about" tone="muted">{shown.about}</Text>
          </div>
          <Page api={api} folder={folder} />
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
      <div style={{ display: 'flex', flexDirection: 'column', width: 220, flexShrink: 0, padding: 12, borderRightWidth: 1, borderColor: colors.hairline, backgroundColor: colors.sidebar }}>
        <SettingsNav pages={pages} />
      </div>
      <SettingsView folder={folder} api={api} pages={pages} />
    </div>
  )
}
