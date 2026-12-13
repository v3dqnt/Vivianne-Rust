// The Reviews page: pull requests on the left, the picked one beside them. GitHub is asked when the page opens.
import { useEffect, useState, useSyncExternalStore } from 'react'
import { Nothing, Pane, Panes } from '../../ui/panes'
import { MergeBox } from './MergeBox'
import { Loaded } from './parts'
import { PullList } from './PullList'
import { PullView } from './PullView'
import { keep as kept } from '../../ui/kept'
import { createReviewsStore, type ReviewsRepository } from './store'

/**
 * The page's state, kept under `keep` (the folder) while the app runs when there is one. `deliver` is the newest
 * one given: the page that shows it sets it again.
 */
export function reviewsFor(keep: string | undefined, repository: ReviewsRepository, deliver: (thread: string, text: string) => Promise<void>) {
  const make = () => {
    const slot = { deliver }
    return { store: createReviewsStore(repository, (thread, text) => slot.deliver(thread, text)), slot }
  }
  return keep ? kept(`reviews ${keep}`, make) : make()
}

export function Reviews({ repository, deliver, at, keep }: {
  repository: ReviewsRepository
  /** Gives a thread a message. */
  deliver: (thread: string, text: string) => Promise<void>
  /** The pull request to open at. */
  at?: number
  /** Keeps what was read under this name (the folder) while the app runs, so coming back shows it at once. */
  keep?: string
}) {
  const [{ store, slot }] = useState(() => reviewsFor(keep, repository, deliver))
  slot.deliver = deliver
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
