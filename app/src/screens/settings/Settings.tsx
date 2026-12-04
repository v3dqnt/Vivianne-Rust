// Settings: the pages down the left, the picked one beside them. Every change is saved as it is made.
import { useState, type ComponentType } from 'react'
import { Row } from '../../ui/button'
import { Scroll } from '../../ui/page'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { backend, type PageProps, type SettingsBackend } from './backend'
import { AppearancePage } from './pages/Appearance'
import { AutomationsPage } from './pages/Automations'
import { CharactersPage } from './pages/Characters'
import { ConnectionsPage } from './pages/Connections'
import { DiagnosticsPage } from './pages/Diagnostics'
import { LayoutPage } from './pages/Layout'
import { MachinesPage } from './pages/Machines'
import { MemoryPage } from './pages/Memory'
import { ProfilePage } from './pages/Profile'
import { ProvidersPage } from './pages/Providers'
import { ReliabilityPage } from './pages/Reliability'
import { SourceControlPage } from './pages/SourceControl'
import { WebPage } from './pages/Web'

export const PAGES: { id: string; title: string; page: ComponentType<PageProps> }[] = [
  { id: 'profile', title: 'Profile', page: ProfilePage },
  { id: 'providers', title: 'Providers', page: ProvidersPage },
  { id: 'reliability', title: 'Reliability', page: ReliabilityPage },
  { id: 'connections', title: 'Connections', page: ConnectionsPage },
  { id: 'web', title: 'Web & computer', page: WebPage },
  { id: 'memory', title: 'Memory', page: MemoryPage },
  { id: 'source-control', title: 'Source control', page: SourceControlPage },
  { id: 'automations', title: 'Automations', page: AutomationsPage },
  { id: 'machines', title: 'Machines', page: MachinesPage },
  { id: 'diagnostics', title: 'Diagnostics', page: DiagnosticsPage },
  { id: 'appearance', title: 'Appearance', page: AppearancePage },
  { id: 'layout', title: 'Layout & shortcuts', page: LayoutPage },
  { id: 'characters', title: 'Characters', page: CharactersPage },
]

export function Settings({ folder, api = backend, at = 'profile' }: { folder: string; api?: SettingsBackend; at?: string }) {
  const { colors } = useLook()
  const [picked, setPicked] = useState(at)
  const shown = PAGES.find(page => page.id === picked) ?? PAGES[0]!
  const Page = shown.page
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minWidth: 0, minHeight: 0 }}>
      <div role="navigation" aria-label="Settings pages" style={{ display: 'flex', flexDirection: 'column', width: 200, flexShrink: 0, gap: 1, padding: 8, borderRightWidth: 1, borderColor: colors.hairline }}>
        {PAGES.map(page => (
          <Row key={page.id} testId={`settings-${page.id}`} label={page.title} selected={page.id === shown.id} onPress={() => setPicked(page.id)}>
            <Text tone={page.id === shown.id ? 'ink' : 'muted'}>{page.title}</Text>
          </Row>
        ))}
      </div>
      <Scroll key={shown.id} width={820}>
        <Text size="lg" weight={600}>{shown.title}</Text>
        <Page api={api} folder={folder} />
      </Scroll>
    </div>
  )
}
