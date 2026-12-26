// The left sidebar, a panel set into the window: the project, its pages, its threads, and Settings and Usage.
import type { ReactNode } from 'react'
import { IconButton, Row } from '../../ui/button'
import { DragArea, framed } from '../../ui/frame'
import { Icon } from '../../ui/icon'
import { SuperbotMark } from '../../ui/superbotMark'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LISTED, listedAs } from './page'
import { Threads } from './Threads'
import { RemoteThreads } from './RemoteThreads'
import type { Machine } from '../../bridge'
import type { PickFolder } from './threadMoves'
import type { Shell } from './useShell'
import { Sliding } from './motion'
import { Head, type Member, type PickPicture } from './Head'
import { CollapseButton } from './CollapseButton'
import { PAGE_ICONS } from './pageIcons'
import { SIDEBAR_WIDTH } from './width'

export { SIDEBAR_WIDTH }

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
    <div role="navigation" aria-label="Sidebar" style={{ display: 'flex', flexDirection: 'column', width: SIDEBAR_WIDTH, height: '100%', flexShrink: 0 }}>
      {framed && (
        <div style={{ display: 'flex', flexDirection: 'row', height: 10, flexShrink: 0 }}>
          <DragArea />
        </div>
      )}
      {sidebar && (
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, minHeight: 0, marginLeft: 10, marginRight: 10, marginBottom: 10, marginTop: framed ? 0 : 10, padding: 10, borderRadius: 8, backgroundColor: colors.surface1 }}>
          <Head sidebar={sidebar} shell={shell} members={members} lights={framed && !onLeft} pickPicture={pickPicture} />
          <Sliding at={LISTED.findIndex(listed => listed.name === listedAs(shell.page))}>
            {LISTED.map(listed => (
              <Row key={listed.name} testId={`page-${listed.name}`} label={listed.title} selected={listedAs(shell.page) === listed.name} marked onPress={() => shell.go({ name: listed.name })}>
                <Icon name={PAGE_ICONS[listed.name]} color={listedAs(shell.page) === listed.name ? colors.accentText : colors.inkSubtle} />
                <Text tone={listedAs(shell.page) === listed.name ? 'ink' : 'muted'}>{listed.title}</Text>
              </Row>
            ))}
          </Sliding>
          <Threads sidebar={sidebar} shell={shell} pickFolder={pickFolder} />
          <RemoteThreads read={remote} shell={shell} />
          <Foot onCollapse={onCollapse}>
            <IconButton testId="page-superbot" icon={<SuperbotMark size={18} />} label="Superbot" selected={shell.page.name === 'superbot'} onPress={() => shell.go({ name: 'superbot' })} />
            <IconButton testId="page-home" icon="explore" label="Explore" selected={shell.page.name === 'home' || shell.page.name === 'explore'} onPress={() => shell.go({ name: 'home' })} />
            <IconButton testId="page-usage" icon="chart" label="Usage" selected={shell.page.name === 'usage'} onPress={() => shell.go({ name: 'usage' })} />
            <IconButton testId="page-settings" icon="settings" label="Settings" onPress={onSettings} />
          </Foot>
        </div>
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
