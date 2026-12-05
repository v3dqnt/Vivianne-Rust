// The left sidebar, the full height of the window: the project, its pages, its threads, and Settings and Usage. While
// Settings is open it holds Settings' own pages instead, and a way back.
import type { ReactNode } from 'react'
import { IconButton, Row } from '../../ui/button'
import { DragArea, framed, TrafficLights } from '../../ui/frame'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LISTED } from './page'
import { Threads } from './Threads'
import type { Shell } from './useShell'
import { Banner, type Member, type PickPicture } from './Banner'
import { fill } from '../../ui/layout'
import { SettingsNav, type SettingsPages } from '../settings/Settings'
import { CollapseButton } from './CollapseButton'

export const SIDEBAR_WIDTH = 248

const PAGE_ICONS: Record<(typeof LISTED)[number]['name'], IconName> = {
  inbox: 'inbox',
  issues: 'issues',
  reviews: 'reviews',
  changes: 'changes',
  pair: 'pair',
}

export function Sidebar({ shell, onLeft, onCollapse, onSettings, members, pickPicture, settings }: {
  shell: Shell
  onLeft: boolean
  onCollapse: () => void
  onSettings: () => void
  members: Member[]
  pickPicture: PickPicture
  /** Settings is open: its pages are listed here, and `onClose` goes back to the project. */
  settings?: { pages: SettingsPages; onClose: () => void }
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
        borderColor: colors.hairline,
        borderRightWidth: onLeft ? 1 : 0,
        borderLeftWidth: onLeft ? 0 : 1,
      }}
    >
      {settings ? (
        <SettingsSide pages={settings.pages} onClose={settings.onClose} onCollapse={onCollapse} lights={framed && !onLeft} />
      ) : sidebar && (
        <>
          <Banner sidebar={sidebar} shell={shell} members={members} pickPicture={pickPicture} lights={framed && !onLeft} />
          <div style={{ display: 'flex', flexDirection: 'column', ...fill, padding: 8 }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
              {LISTED.map(listed => (
                <Row key={listed.name} testId={`page-${listed.name}`} label={listed.title} selected={shell.page.name === listed.name} onPress={() => shell.go({ name: listed.name })}>
                  <Icon name={PAGE_ICONS[listed.name]} color={colors.inkSubtle} />
                  <Text tone={shell.page.name === listed.name ? 'ink' : 'muted'}>{listed.title}</Text>
                </Row>
              ))}
            </div>
            <Threads sidebar={sidebar} shell={shell} />
            {/* The foot is set apart from the threads above by a line, as the strip is from the page. */}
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

/** Settings' pages in the sidebar, under a way back to where you were. */
function SettingsSide({ pages, onClose, onCollapse, lights }: { pages: SettingsPages; onClose: () => void; onCollapse: () => void; lights: boolean }) {
  const { colors } = useLook()
  return (
    <>
      {/* The same height as the page's top line beside it, so the two read as one bar. */}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, height: 48, flexShrink: 0, paddingLeft: 8, paddingRight: lights ? 4 : 8, borderBottomWidth: 1, borderColor: colors.hairline }}>
        {framed ? <DragArea /> : <div style={{ display: 'flex', flexGrow: 1 }} />}
        {lights && <TrafficLights />}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 10, padding: 8 }}>
        <Row testId="settings-close" label="Close Settings" onPress={onClose}>
          <Icon name="back" color={colors.inkSubtle} />
          <Text tone="muted">Back to the app</Text>
        </Row>
        <div style={{ display: 'flex', paddingLeft: 10, paddingTop: 4, flexShrink: 0 }}>
          <Text size="base" weight={600}>Settings</Text>
        </div>
        <SettingsNav pages={pages} />
        <Foot onCollapse={onCollapse} />
      </div>
    </>
  )
}

/** The sidebar's last line, set apart by a line: Explore, Usage and Settings, and hiding the sidebar at the far end. */
function Foot({ onCollapse, children }: { onCollapse: () => void; children?: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, marginTop: 4, paddingTop: 8, flexShrink: 0, borderTopWidth: 1, borderColor: colors.hairline }}>
      {children}
      <div style={{ display: 'flex', flexGrow: 1 }} />
      <CollapseButton onPress={onCollapse} />
    </div>
  )
}
