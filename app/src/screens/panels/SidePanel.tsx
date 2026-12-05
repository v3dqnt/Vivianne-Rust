// The panel beside the page: files, a terminal, what runs in the background, the trace, and the dev server.
import { useState } from 'react'
import { devServer, files, performanceLog, terminal, trace } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { useLook } from '../../ui/theme'
import { ActivityPanel, type ActivityCalls } from './ActivityPanel'
import { FilesPanel } from './FilesPanel'
import { RunPanel } from './RunPanel'
import { TerminalPanel } from './TerminalPanel'
import { TracePanel } from './TracePanel'
import { fill } from '../../ui/layout'

export const panelCalls = { files, terminal, trace, devServer, performanceLog }

export type PanelCalls = typeof panelCalls

const TABS = [['files', 'Files'], ['terminal', 'Terminal'], ['activity', 'Activity'], ['trace', 'Trace'], ['run', 'Run']] as const

export type Tab = (typeof TABS)[number][0]

export function SidePanel({ folder, thread, activity, onClose, calls = panelCalls, at = 'files' }: {
  folder: string
  /** The open thread's id, for its trace. */
  thread: string | null
  /** The open thread's conversation, for what it runs. */
  activity: ActivityCalls | null
  onClose: () => void
  calls?: PanelCalls
  at?: Tab
}) {
  const { colors } = useLook()
  const [tab, setTab] = useState<Tab>(at)
  const needsThread = <ActivityPanel chat={null} />
  return (
    <div role="complementary" aria-label="Side panel" style={{ display: 'flex', flexDirection: 'column', width: 460, flexShrink: 0, height: '100%', minHeight: 0, borderLeftWidth: 1, borderColor: colors.hairline }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, padding: 8, flexShrink: 0 }}>
        {TABS.map(([id, title]) => <PressButton key={id} testId={`panel-${id}`} kind="quiet" selected={tab === id} onPress={() => setTab(id)}>{title}</PressButton>)}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <IconButton testId="panel-close" icon="close" label="Close the side panel" onPress={onClose} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
        {tab === 'files' && <FilesPanel key={folder} root={folder} calls={calls.files} />}
        {tab === 'terminal' && <TerminalPanel key={folder} folder={folder} open={calls.terminal} />}
        {tab === 'activity' && (activity ? <ActivityPanel key={thread} chat={activity} /> : needsThread)}
        {tab === 'trace' && <TracePanel key={thread} thread={thread} open={calls.trace} />}
        {tab === 'run' && <RunPanel key={folder} folder={folder} server={calls.devServer} log={calls.performanceLog} />}
      </div>
    </div>
  )
}
