// The Issues page: the repository's issues found, grouped and ordered, as a list or a board, with the picked one
// beside them; a new issue, edits in place, several at once, and Linear's when it is connected. What GitHub and its
// people wrote is a stranger's text, shown as written.
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import type { linearIssues } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { KeysBox } from '../../ui/keysBox'
import { keep as kept } from '../../ui/kept'
import { Nothing, Pane, PaneHead, Panes } from '../../ui/panes'
import { usePageKeys, type PageKeys } from '../../ui/pageKeys'
import { useSend, type Sender } from '../../ui/send'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { fill } from '../../ui/layout'
import { Board } from './Board'
import { BulkBox, NewBox } from './boxes'
import { Open } from './Detail'
import { Bar, Filters, Head, issueItems, useBoard, useShown } from './List'
import { LinearList } from './Linear'
import { createIssuesStore, type Holder, type IssuesDeveloper, type IssuesRepository, type Linear, type Memory } from './store'

export type { IssuesRepository } from './store'
export type { Linear } from './store'
export type LinearApi = typeof linearIssues

/** The page's state, kept under `keep` (the folder) while the app runs, so coming back shows what was read at once. */
export function issuesFor(keep: string | undefined, repository: IssuesRepository, dev?: IssuesDeveloper, linear?: Linear, memory?: Memory) {
  const make = () => {
    // What the page gives is set again at each draw: a store made earlier, by reading ahead, has it when a button is pressed.
    const holder: Holder = { dev, linear }
    return { store: createIssuesStore(repository, holder, memory, keep), holder }
  }
  return keep ? kept(`issues-page ${keep}`, make) : make()
}

export function Issues({ repository: repo, linear, keep, send: sender, keys, developer: dev, memory, at, onOpenPull }: {
  repository: IssuesRepository
  linear: Linear
  /** The folder: keeps what was read while the app runs, so coming back shows it at once. */
  keep?: string
  send?: Sender
  keys?: PageKeys
  developer?: IssuesDeveloper
  memory?: Memory
  /** The issue to open at. */
  at?: number
  /** Opens a pull request on the Reviews page. */
  onOpenPull?: (number: number) => void
}) {
  const [{ store, holder }] = useState(() => issuesFor(keep, repo, dev, linear, memory))
  if (dev) holder.dev = dev
  holder.linear = linear
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const send = useSend(sender)
  const { colors } = useLook()
  const [help, setHelp] = useState(false)
  const focusSearch = useRef<(() => void) | null>(null)
  useEffect(() => {
    void store.readList()
    void store.readLinear()
    if (store.snapshot().view === 'board') void store.readOther()
  }, [store])
  useEffect(() => {
    if (at !== undefined) store.pick(at)
  }, [store, at])
  const shown = useShown(state)
  const board = useBoard(state)
  const viewer = state.list && 'value' in state.list ? state.list.value.viewer ?? null : null
  const numbers = (shown ?? []).map(issue => issue.number)
  const move = (by: 1 | -1) => {
    const now = state.picked === null ? -1 : numbers.indexOf(state.picked)
    const next = numbers[now < 0 ? (by === 1 ? 0 : numbers.length - 1) : Math.min(numbers.length - 1, Math.max(0, now + by))]
    if (next !== undefined) store.pick(next)
  }
  usePageKeys(keys, {
    next: () => move(1),
    previous: () => move(-1),
    open: () => state.picked === null && numbers[0] !== undefined && store.pick(numbers[0]),
    search: () => focusSearch.current?.(),
    help: () => setHelp(true),
  })
  const titles = (number: number) => (state.list && 'value' in state.list ? state.list.value.rows.find(row => row.number === number)?.title ?? '' : '')
  const ask = (message: { text: string; said: string }) => send.ask(message)
  /** One thing above the rows: it carries its own width and the list's 8 of margin, and words start 8 further in. */
  const above = (key: string, child: ReactNode) => <div key={key} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}><div style={{ display: 'flex', flexDirection: 'column', paddingLeft: key === 'head' || key === 'filters' ? 0 : 8 }}>{child}</div></div>
  return (
    <Panes>
      <Pane testId="pane-list" list>
        <PaneHead
          title="Issues"
          about="The repository's issues, and what Linear assigned you."
          end={
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2 }}>
              <IconButton testId="issue-new" icon="plus" label="New issue" onPress={store.openDraft} />
              <IconButton testId="issue-select" icon="check" label={state.selecting ? 'Stop picking several issues' : 'Pick several issues'} selected={state.selecting} onPress={() => store.setSelecting(!state.selecting)} />
              <IconButton testId="issues-refresh" icon="refresh" label="Refresh" onPress={() => void store.readList()} />
            </div>
          }
        />
        {/* Only the rows in sight are laid out: a repository can have hundreds of issues. */}
        <virtual-list estimatedItemHeight={44} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          {above('head', <Head state={state} store={store} />)}
          {above('filters', <Filters state={state} store={store} focusSearch={focusSearch} />)}
          {state.selecting && above('bar', <Bar state={state} store={store} shown={numbers} />)}
          {send.said && above('sent', <Text testId="sent" size="xs" tone="muted">{send.said}</Text>)}
          {state.list && 'problem' in state.list && above('problem', <Text testId="read-problem" tone="danger">{state.list.problem}</Text>)}
          {state.listProblem && above('list-problem', <Text testId="list-problem" tone="danger">{`${state.listProblem} Showing what was read before.`}</Text>)}
          {!state.list && above('reading', <Text tone="subtle">Reading…</Text>)}
          {issueItems(state, store, shown)}
          {state.list && 'value' in state.list && state.list.value.capped && above('capped', <Text size="xs" tone="subtle">There are more than are listed here.</Text>)}
          <LinearList key="linear" state={state} store={store} onSend={ask} />
          <div key="foot" style={{ display: 'flex', width: '100%', height: 16 }} />
        </virtual-list>
      </Pane>
      <Pane testId="pane-detail">
        {state.picked === null ? (
          state.view === 'board' ? <Board state={state} store={store} rows={board} /> : <Nothing title="Pick an issue." hint="Its words and comments show here." />
        ) : (
          <>
            {state.view === 'board' && <div style={{ display: 'flex', paddingLeft: 6, paddingBottom: 4 }}><PressButton testId="back-to-board" kind="quiet" onPress={() => store.pick(null)}>Back to the board</PressButton></div>}
            <Open key={state.picked} state={state} store={store} viewer={viewer} onSend={ask} onOpenPull={onOpenPull} />
          </>
        )}
      </Pane>
      <NewBox state={state} store={store} />
      <BulkBox state={state} store={store} titles={titles} />
      {send.box}
      {help && <KeysBox onClose={() => setHelp(false)} />}
    </Panes>
  )
}
