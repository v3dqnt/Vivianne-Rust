// The Git tab: one row of tabs over the client's pages. The rest of the row moves the window, whose own buttons lie at
// its far end.
import type { ReactNode } from 'react'
import { Choice } from '../../ui/controls'
import { DragArea } from '../../ui/frame'
import { fill } from '../../ui/layout'
import { STRIP, UnderTabs } from '../../ui/panes'
import { GIT_TABS, type GitTab } from '../shell/page'

export function GitTabs({ tab, onPick, children }: { tab: GitTab; onPick: (tab: GitTab) => void; children: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div testId="git-tabs" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, height: STRIP, paddingLeft: 6 }}>
        <Choice testId="git" value={tab} onPick={onPick} options={GIT_TABS} />
        <DragArea />
      </div>
      <UnderTabs.Provider value={true}>{children}</UnderTabs.Provider>
    </div>
  )
}
