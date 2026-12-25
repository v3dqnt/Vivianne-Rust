// The Reviews page: pull requests on the left, the picked one beside them. GitHub is asked when the page opens.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import type { developer } from '../../bridge'
import { KeysBox } from '../../ui/keysBox'
import { Nothing, Pane, Panes } from '../../ui/panes'
import { usePageKeys, type PageKeys } from '../../ui/pageKeys'
import { useSend, type Sender } from '../../ui/send'
import { useSplit } from '../../ui/useSplit'
import { MergeBox } from './MergeBox'
import { Loaded } from './parts'
import { PullList } from './PullList'
import { PullView } from './PullView'
import { SubmitBox } from './SubmitBox'
import { Text } from '../../ui/text'
import { keep as kept } from '../../ui/kept'
import { matchesFilter } from '../../ui/diffFiles'
import { createReviewsStore, type Memory, type ReviewsDeveloper, type ReviewsRepository } from './store'

/**
 * The page's state, kept under `keep` (the folder) while the app runs when there is one. `deliver` is the newest
 * one given: the page that shows it sets it again.
 */
export function reviewsFor(keep: string | undefined, repository: ReviewsRepository, deliver: (thread: string, text: string) => Promise<void>, dev?: ReviewsDeveloper, memory?: Memory) {
  const make = () => {
    // What the page gives is set again at each draw: a store made earlier, by reading ahead, has it when a button is pressed.
    const slot = { deliver, dev }
    return { store: createReviewsStore(repository, (thread, text) => slot.deliver(thread, text), slot, memory, keep), slot }
  }
  return keep ? kept(`reviews ${keep}`, make) : make()
}


export function Reviews({ repository, deliver, at, keep, send: sender, keys, developer: dev, memory, onOpenIssue }: {
  repository: ReviewsRepository
  /** Gives a thread a message. */
  deliver: (thread: string, text: string) => Promise<void>
  /** The pull request to open at. */
  at?: number
  /** Keeps what was read under this name (the folder) while the app runs, so coming back shows it at once. */
  keep?: string
  /** Where something is sent to Vivianne. */
  send?: Sender
  /** The window's keys, for the page's own. */
  keys?: PageKeys
  /** What the page asks beyond the repository's reads, so tests give a stand-in. */
  developer?: ReviewsDeveloper
  memory?: Memory
  /** Opens an issue on the Issues page. */
  onOpenIssue?: (number: number) => void
}) {
  const [{ store, slot }] = useState(() => reviewsFor(keep, repository, deliver, dev, memory))
  slot.deliver = deliver
  if (dev) slot.dev = dev
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const toSend = useSend(sender)
  const [split, toggleSplit] = useSplit()
  const [help, setHelp] = useState(false)
  const focusSearch = useRef<(() => void) | null>(null)
  const focusFilter = useRef<(() => void) | null>(null)
  useEffect(() => {
    void store.readList()
  }, [store])
  useEffect(() => {
    if (at !== undefined) store.pick(at)
  }, [store, at])
  const detail = state.detail && 'value' in state.detail ? state.detail.value : null
  const wanted = state.search.trim().toLowerCase()
  const rows = state.list && 'value' in state.list ? state.list.value.rows : []
  const listed = rows.filter(pull => !wanted || `${pull.title} #${pull.number} ${pull.branch} ${pull.author}`.toLowerCase().includes(wanted))
  const files = detail ? detail.files.rows.filter(file => matchesFilter(file.name, state.filter)).map(file => file.name) : []
  const move = (by: 1 | -1) => {
    if (state.tab === 'files' && detail) return store.step(files, by)
    const at_ = listed.findIndex(pull => pull.number === state.picked)
    const next = listed[at_ < 0 ? (by === 1 ? 0 : listed.length - 1) : Math.min(listed.length - 1, Math.max(0, at_ + by))]
    if (next) store.pick(next.number)
  }
  usePageKeys(keys, {
    next: () => move(1),
    previous: () => move(-1),
    open: () => {
      if (state.tab === 'files' && state.current) return store.toggleFile(state.current)
      if (state.picked === null && listed[0]) store.pick(listed[0].number)
    },
    viewed: () => {
      const file = state.current && detail?.files.rows.find(row => row.name === state.current)
      if (file) store.toggleViewed(file.name, file.diff)
    },
    search: () => (state.tab === 'files' ? focusFilter : focusSearch).current?.(),
    help: () => setHelp(true),
  })
  return (
    <Panes>
      <Pane testId="pane-list" list>
        <PullList state={state} store={store} focusSearch={focusSearch} />
      </Pane>
      <Pane testId="pane-detail">
        {state.picked === null ? (
          <Nothing title="Pick a pull request." hint="Its conversation, files and checks show here." />
        ) : detail ? (
          <>
            {toSend.said && <div style={{ display: 'flex', paddingLeft: 16, paddingBottom: 4 }}><Text testId="sent" size="xs" tone="muted">{toSend.said}</Text></div>}
            <PullView detail={detail} state={state} store={store} onSend={message => toSend.ask(message)} onOpenIssue={onOpenIssue} split={split} onSplit={toggleSplit} focusFilter={focusFilter} />
          </>
        ) : (
          <div style={{ display: 'flex', padding: 16 }}>
            <Loaded read={state.detail}>{() => null}</Loaded>
          </div>
        )}
      </Pane>
      {state.merging && state.picked !== null && <MergeBox number={state.picked} box={state.merging} store={store} />}
      {state.submit && state.picked !== null && <SubmitBox number={state.picked} state={state} store={store} />}
      {toSend.box}
      {help && <KeysBox onClose={() => setHelp(false)} />}
    </Panes>
  )
}
