// The left sidebar, the full height of the window: the project, its pages, its threads, and Settings and Usage.
import type { ReactNode } from 'react'
import { IconButton, Row } from '../../ui/button'
import { framed } from '../../ui/frame'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LISTED } from './page'
import { Threads } from './Threads'
import { RemoteThreads } from './RemoteThreads'
import type { Machine } from '../../bridge'
import type { PickFolder } from './threadMoves'
import type { Shell } from './useShell'
import { Sliding } from './motion'
import { Banner, type Member, type PickPicture } from './Banner'
import { fill } from '../../ui/layout'
import { CollapseButton } from './CollapseButton'
import { SIDEBAR_WIDTH } from './width'

export { SIDEBAR_WIDTH }

const PAGE_ICONS: Record<(typeof LISTED)[number]['name'], IconName> = {
  inbox: 'inbox',
  issues: 'issues',
  reviews: 'reviews',
  changes: 'changes',
  pair: 'pair',
}

export function Sidebar({ remote, shell, onLeft, onCollapse, onSettings, members, pickPicture, pickFolder }: {
  remote?: () => Machine[]
  shell: Shell
  pickFolder: PickFolder
  onLeft: boolean
  onCollapse: () => void
  onSettings: () => void
  members: Member[]
  pickPicture: PickPicture
}) {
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
      }}
    >
      {sidebar && (
        <>
          <Banner sidebar={sidebar} shell={shell} members={members} pickPicture={pickPicture} lights={framed && !onLeft} />
          <div style={{ display: 'flex', flexDirection: 'column', ...fill, padding: 8 }}>
            <Sliding at={LISTED.findIndex(listed => listed.name === shell.page.name)}>
              {LISTED.map(listed => (
                <Row key={listed.name} testId={`page-${listed.name}`} label={listed.title} selected={shell.page.name === listed.name} marked onPress={() => shell.go({ name: listed.name })}>
                  <Icon name={PAGE_ICONS[listed.name]} color={shell.page.name === listed.name ? colors.accentText : colors.inkSubtle} />
                  <Text tone={shell.page.name === listed.name ? 'ink' : 'muted'}>{listed.title}</Text>
                </Row>
              ))}
            </Sliding>
            <Threads sidebar={sidebar} shell={shell} pickFolder={pickFolder} />
            <RemoteThreads read={remote} shell={shell} />
            <Foot onCollapse={onCollapse}>
              <IconButton testId="page-home" icon="explore" label="Explore" selected={shell.page.name === 'home' || shell.page.name === 'explore'} onPress={() => shell.go({ name: 'home' })} />
              <IconButton testId="page-usage" icon="chart" label="Usage" selected={shell.page.name === 'usage'} onPress={() => shell.go({ name: 'usage' })} />
              <IconButton testId="page-settings" icon="settings" label="Settings" onPress={onSettings} />
            </Foot>
          </div>
        </>
      )}
    </div>
  )
}

/** The sidebar's last line: Explore, Usage and Settings, and hiding the sidebar at the far end. */
function Foot({ onCollapse, children }: { onCollapse: () => void; children?: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, marginTop: 4, paddingTop: 8, flexShrink: 0 }}>
      {children}
      <div style={{ display: 'flex', flexGrow: 1 }} />
      <CollapseButton onPress={onCollapse} />
    </div>
  )
}
