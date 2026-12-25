// The Changes page: the Timeline on the left and the picked file's diff beside it. It looks again every two seconds
// while it shows. Before a commit it can review the files, warn of what stands in the way, and take a finding or a line
// to Vivianne.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { step } from '../../ui/diffFiles'
import { keep } from '../../ui/kept'
import { useLook } from '../../ui/theme'
import { Choice } from '../../ui/controls'
import { Detail } from './Detail'
import { Feed } from './Feed'
import { CommitBox, Discard } from './dialogs'
import { Pane, PaneHead, Panes } from '../../ui/panes'
import { KeysBox } from '../../ui/keysBox'
import { matchesFilter } from '../../ui/diffFiles'
import { usePageKeys, type PageKeys } from '../../ui/pageKeys'
import { useSend, type Sender } from '../../ui/send'
import { useSplit } from '../../ui/useSplit'
import { Text } from '../../ui/text'
import { createChangesStore, type Developer, type Memory } from './store'
import { Timeline } from './Timeline'
import { WorkingTree } from './WorkingTree'
import { fill } from '../../ui/layout'

const POLL = 2000

/** The page's state for `root`, kept while the app runs so coming back shows what was read at once. */
export const changesFor = (root: string, dev?: Developer, memory?: Memory) => keep(`changes ${root}`, () => createChangesStore(root, dev, memory))

export function Changes({ root, onOpenPull, send: sender, keys, developer: dev, memory }: {
  root: string
  onOpenPull: (number: number) => void
  /** Where something is sent to Vivianne. */
  send?: Sender
  /** The window's keys, for the page's own. */
  keys?: PageKeys
  /** What the page asks beyond git, so tests give a stand-in. */
  developer?: Developer
  memory?: Memory
}) {
  const { colors } = useLook()
  const [store] = useState(() => changesFor(root, dev, memory))
  store.setCurrent(() => sender?.current ?? null)
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const send = useSend(sender)
  const [split, toggleSplit] = useSplit()
  const [help, setHelp] = useState(false)
  const focusFilter = useRef<(() => void) | null>(null)
  useEffect(() => {
    void store.refresh()
    void store.readReview()
    const timer = setInterval(() => void store.refresh(), POLL)
    return () => clearInterval(timer)
  }, [store])
  const names = (state.view?.work ?? []).map(file => file.path).filter(path => matchesFilter(path, state.filter))
  const path = state.picked?.of === 'work' ? state.picked.path : null
  const go = (by: 1 | -1) => {
    const next = step(names, path, by)
    if (next) store.pick({ of: 'work', path: next })
  }
  usePageKeys(keys, {
    next: () => go(1),
    previous: () => go(-1),
    open: () => !path && names[0] && store.pick({ of: 'work', path: names[0] }),
    viewed: () => path && store.toggleViewed(path),
    search: () => focusFilter.current?.(),
    help: () => setHelp(true),
  })
  const toSend = (message: { text: string; said: string }, after?: () => void) => send.ask(message, after)
  return (
    <Panes>
      <Pane testId="pane-list" list>
        <PaneHead title="Changes" about="What was asked, what changed, and where it went." />
        {state.problem && <div style={{ display: 'flex', paddingLeft: 16, paddingRight: 8, paddingBottom: 6 }}><Text testId="changes-problem" tone="danger">{state.problem}</Text></div>}
        <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 6, paddingRight: 8, paddingBottom: 4 }}>
          <Choice testId="lens" value={state.lens} onPick={lens => store.show(lens)} options={[{ id: 'feed', label: 'Feed' }, { id: 'timeline', label: 'Timeline' }]} />
        </div>
        {send.said && <div style={{ display: 'flex', paddingLeft: 16, paddingRight: 8, paddingBottom: 4 }}><Text testId="sent" size="xs" tone="muted">{send.said}</Text></div>}
        {/* Only the rows in sight are laid out: a history is as long as the repository's. */}
        <virtual-list estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <WorkingTree state={state} store={store} focusFilter={focusFilter} onSend={message => toSend(message)} />
          {state.lens === 'feed' ? <Feed state={state} store={store} onOpenPull={onOpenPull} /> : <Timeline state={state} store={store} onOpenPull={onOpenPull} />}
        </virtual-list>
      </Pane>
      <Pane testId="pane-detail">
        <Detail state={state} store={store} split={split} onSplit={toggleSplit} onSend={message => toSend(message, state.asking ? store.sent : undefined)} />
      </Pane>
      {state.discard && <Discard question={state.discard} store={store} />}
      {state.commit && <CommitBox box={state.commit} staged={state.view?.work.some(file => file.staged) ?? false} store={store} />}
      {send.box}
      {help && <KeysBox onClose={() => setHelp(false)} />}
    </Panes>
  )
}
