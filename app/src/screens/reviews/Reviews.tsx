// The Reviews page: pull requests on the left, the picked one beside them. GitHub is asked when the page opens.
import { useEffect, useState, useSyncExternalStore } from 'react'
import { Text } from '../../ui/text'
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
    <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minWidth: 0, minHeight: 0 }}>
      <PullList state={state} store={store} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, minHeight: 0 }}>
        {state.picked === null ? (
          <div style={{ display: 'flex', flexGrow: 1, alignItems: 'center', justifyContent: 'center' }}>
            <Text tone="subtle">Pick a pull request.</Text>
          </div>
        ) : state.detail && 'value' in state.detail ? (
          <PullView detail={state.detail.value} state={state} store={store} />
        ) : (
          <div style={{ display: 'flex', padding: 16 }}>
            <Loaded read={state.detail}>{() => null}</Loaded>
          </div>
        )}
      </div>
      {state.merging && state.picked !== null && <MergeBox number={state.picked} box={state.merging} store={store} />}
    </div>
  )
}
