// The Reviews page: pull requests on the left, the picked one beside them. GitHub is asked when the page opens.
import { useEffect, useState, useSyncExternalStore } from 'react'
import { Nothing, Pane, Panes } from '../../ui/panes'
import { MergeBox } from './MergeBox'
import { Loaded } from './parts'
import { PullList } from './PullList'
import { PullView } from './PullView'
import { createReviewsStore, type ReviewsRepository } from './store'

export function Reviews({ repository, deliver, at }: {
  repository: ReviewsRepository
  /** Gives a thread a message. */
  deliver: (thread: string, text: string) => Promise<void>
  /** The pull request to open at. */
  at?: number
}) {
  const [store] = useState(() => createReviewsStore(repository, deliver))
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  useEffect(() => {
    void store.readList()
  }, [store])
  useEffect(() => {
    if (at !== undefined) store.pick(at)
  }, [store, at])
  return (
    <Panes>
      <Pane testId="pane-list" width={400}>
        <PullList state={state} store={store} />
      </Pane>
      <Pane testId="pane-detail">
        {state.picked === null ? (
          <Nothing title="Pick a pull request." hint="Its conversation, files and checks show here." />
        ) : state.detail && 'value' in state.detail ? (
          <PullView detail={state.detail.value} state={state} store={store} />
        ) : (
          <div style={{ display: 'flex', padding: 16 }}>
            <Loaded read={state.detail}>{() => null}</Loaded>
          </div>
        )}
      </Pane>
      {state.merging && state.picked !== null && <MergeBox number={state.picked} box={state.merging} store={store} />}
    </Panes>
  )
}
