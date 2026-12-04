// The left sidebar, the full height of the window: the project, its pages, its threads, and Settings and Usage.
import { IconButton, Row } from '../../ui/button'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LISTED } from './page'
import { Threads } from './Threads'
import type { Shell } from './useShell'
import { Banner, type Member, type PickPicture } from './Banner'

export const SIDEBAR_WIDTH = 248

const PAGE_ICONS: Record<(typeof LISTED)[number]['name'], IconName> = {
  inbox: 'inbox',
  issues: 'issues',
  reviews: 'reviews',
  changes: 'changes',
  pair: 'pair',
}

export function Sidebar({ shell, onLeft, onCollapse, members, pickPicture, panel, onPanel }: { shell: Shell; onLeft: boolean; onCollapse: () => void; members: Member[]; pickPicture: PickPicture; panel: boolean; onPanel: () => void }) {
  const { colors } = useLook()
  const sidebar = shell.sidebar
  return (
    <div
      role="navigation"
      aria-label="Sidebar"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: SIDEBAR_WIDTH,
        height: '100%',
        flexShrink: 0,
        backgroundColor: colors.sidebar,
        borderColor: colors.hairline,
        borderRightWidth: onLeft ? 1 : 0,
        borderLeftWidth: onLeft ? 0 : 1,
      }}
    >
      {sidebar && (
        <>
          <Banner sidebar={sidebar} shell={shell} members={members} pickPicture={pickPicture} onCollapse={onCollapse} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0, padding: 8 }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
              {LISTED.map(listed => (
                <Row key={listed.name} testId={`page-${listed.name}`} label={listed.title} selected={shell.page.name === listed.name} onPress={() => shell.go({ name: listed.name })}>
                  <Icon name={PAGE_ICONS[listed.name]} color={colors.inkSubtle} />
                  <Text tone={shell.page.name === listed.name ? 'ink' : 'muted'}>{listed.title}</Text>
                </Row>
              ))}
            </div>
            <Threads sidebar={sidebar} shell={shell} />
            <div style={{ display: 'flex', flexDirection: 'row', gap: 2, paddingTop: 4, flexShrink: 0 }}>
              <IconButton testId="page-settings" icon="settings" label="Settings" selected={shell.page.name === 'settings'} onPress={() => shell.go({ name: 'settings' })} />
              <IconButton testId="page-usage" icon="chart" label="Usage" selected={shell.page.name === 'usage'} onPress={() => shell.go({ name: 'usage' })} />
              <div style={{ display: 'flex', flexGrow: 1 }} />
              <IconButton testId="side-panel" icon="panel" label={panel ? 'Close the side panel' : 'Open the side panel'} selected={panel} onPress={onPanel} />
            </div>
          </div>
        </>
      )}
    </div>
  )
}
