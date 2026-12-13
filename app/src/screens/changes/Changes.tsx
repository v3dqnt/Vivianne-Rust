// The Changes page: the Timeline on the left and the picked file's diff beside it. It looks again every two seconds
// while it shows.
import { useEffect, useState, useSyncExternalStore } from 'react'
import { keep } from '../../ui/kept'
import { useLook } from '../../ui/theme'
import { PressButton } from '../../ui/button'
import { Detail } from './Detail'
import { Feed } from './Feed'
import { CommitBox, Discard } from './dialogs'
import { Pane, PaneHead, Panes } from '../../ui/panes'
import { Text } from '../../ui/text'
import { createChangesStore } from './store'
import { Timeline } from './Timeline'
import { WorkingTree } from './WorkingTree'
import { fill } from '../../ui/layout'

const POLL = 2000

/** The page's state for `root`, kept while the app runs so coming back shows what was read at once. */
export const changesFor = (root: string) => keep(`changes ${root}`, () => createChangesStore(root))

export function Changes({ root, onOpenPull }: { root: string; onOpenPull: (number: number) => void }) {
  const { colors } = useLook()
  const [store] = useState(() => changesFor(root))
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  useEffect(() => {
    void store.refresh()
    const timer = setInterval(() => void store.refresh(), POLL)
    return () => clearInterval(timer)
  }, [store])
  return (
    <Panes>
      <Pane testId="pane-list" width={440}>
        {state.problem && <div style={{ display: 'flex', padding: 8 }}><Text testId="changes-problem" tone="danger">{state.problem}</Text></div>}
        <PaneHead title="Changes" about="What was asked, what changed, and where it went." />
        <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, gap: 4, paddingLeft: 12, paddingRight: 12, paddingBottom: 4 }}>
          <PressButton testId="lens-feed" kind="quiet" selected={state.lens === 'feed'} onPress={() => store.show('feed')}>Feed</PressButton>
          <PressButton testId="lens-timeline" kind="quiet" selected={state.lens === 'timeline'} onPress={() => store.show('timeline')}>Timeline</PressButton>
        </div>
        {/* Only the rows in sight are laid out: a history is as long as the repository's. */}
        <virtual-list estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <WorkingTree state={state} store={store} />
          {state.lens === 'feed' ? <Feed state={state} store={store} onOpenPull={onOpenPull} /> : <Timeline state={state} store={store} onOpenPull={onOpenPull} />}
        </virtual-list>
      </Pane>
      <Pane testId="pane-detail">
        <Detail state={state} />
      </Pane>
      {state.discard && <Discard question={state.discard} store={store} />}
      {state.commit && <CommitBox box={state.commit} staged={state.view?.work.some(file => file.staged) ?? false} store={store} />}
    </Panes>
  )
}
