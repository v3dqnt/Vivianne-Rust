// The Changes page: the Timeline on the left and the picked file's diff beside it. It looks again every two seconds
// while it shows.
import { useEffect, useState, useSyncExternalStore } from 'react'
import { useLook } from '../../ui/theme'
import { Detail } from './Detail'
import { CommitBox, Discard } from './dialogs'
import { Text } from '../../ui/text'
import { createChangesStore } from './store'
import { Timeline } from './Timeline'
import { WorkingTree } from './WorkingTree'
import { fill } from '../../ui/layout'

const POLL = 2000

export function Changes({ root, onOpenPull }: { root: string; onOpenPull: (number: number) => void }) {
  const { colors } = useLook()
  const [store] = useState(() => createChangesStore(root))
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  useEffect(() => {
    void store.refresh()
    const timer = setInterval(() => void store.refresh(), POLL)
    return () => clearInterval(timer)
  }, [store])
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: 420, flexShrink: 0, minHeight: 0, borderRightWidth: 1, borderColor: colors.hairline }}>
        {state.problem && <div style={{ display: 'flex', padding: 8 }}><Text testId="changes-problem" tone="danger">{state.problem}</Text></div>}
        {/* Only the rows in sight are laid out: a history is as long as the repository's. */}
        <virtual-list estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <WorkingTree state={state} store={store} />
          <Timeline state={state} store={store} onOpenPull={onOpenPull} />
        </virtual-list>
      </div>
      <Detail state={state} />
      {state.discard && <Discard question={state.discard} store={store} />}
      {state.commit && <CommitBox box={state.commit} staged={state.view?.work.some(file => file.staged) ?? false} store={store} />}
    </div>
  )
}
