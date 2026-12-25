// The Git client's first page: every commit with the graph of its branches, and the picked one beside the list.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { gitHistory } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Field } from '../../../ui/field'
import { keep } from '../../../ui/kept'
import { KeysBox } from '../../../ui/keysBox'
import { fill } from '../../../ui/layout'
import { usePageKeys, type PageKeys } from '../../../ui/pageKeys'
import { Nothing, Panes } from '../../../ui/panes'
import { useSend, type Sender } from '../../../ui/send'
import { Text } from '../../../ui/text'
import { useLook } from '../../../ui/theme'
import { useSplit } from '../../../ui/useSplit'
import { Commits } from './Commits'
import { CommitView } from './CommitView'
import { ScopeBox, scopeWords } from './ScopeBox'
import { createHistoryStore, type HistoryStore } from './store'

const POLL = 2000

/** The page's state for `root`, kept while the app runs so coming back shows what was read at once. */
export const historyFor = (root: string) => keep(`git ${root}`, () => createHistoryStore(gitHistory(root)))

export function History({ store, send: sender, keys }: { store: HistoryStore; send?: Sender; keys?: PageKeys }) {
  const { colors } = useLook()
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const send = useSend(sender)
  const [split, toggleSplit] = useSplit()
  const [choosing, setChoosing] = useState(false)
  const [help, setHelp] = useState(false)
  const focusSearch = useRef<(() => void) | null>(null)
  useEffect(() => {
    void store.start().then(store.look)
    const timer = setInterval(() => void store.look(), POLL)
    return () => clearInterval(timer)
  }, [store])
  usePageKeys(keys, { next: () => store.step(1), previous: () => store.step(-1), search: () => focusSearch.current?.(), help: () => setHelp(true) })
  const { extent, problem, picked, typed } = state
  return (
    <Panes>
      <div testId="history" style={{ display: 'flex', flexDirection: 'column', ...fill, flexGrow: picked ? 4 : 1 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, paddingLeft: 16, paddingRight: 16, paddingTop: 4, paddingBottom: 8 }}>
          <PressButton testId="scope" label="Choose which branch's commits are listed" onPress={() => setChoosing(true)}>{scopeWords(state.scope)}</PressButton>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
            <Field testId="history-search" label="Search the commits" placeholder="Search, or author: branch: after: before:  ( / )" value={typed} onChange={text => void store.search(text)} focus={focusSearch} />
          </div>
          {extent && typed.trim() !== '' && <Text testId="found" size="xs" tone="subtle">{`${extent.shown.toLocaleString('en')} found`}</Text>}
        </div>
        {send.said && <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 16, paddingBottom: 4 }}><Text size="xs" tone="muted">{send.said}</Text></div>}
        {problem && extent && <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 16, paddingRight: 16, paddingBottom: 6 }}><Text testId="history-problem" tone="danger">{problem}</Text></div>}
        {!extent ? (
          <Nothing title={problem ?? 'Reading…'} />
        ) : extent.shown === 0 && extent.ended ? (
          <Nothing title={typed.trim() ? 'No commit matches' : 'No commits yet'} hint={typed.trim() ? 'Try fewer words, or another branch.' : 'They are listed here once there is one.'} />
        ) : (
          <Commits state={state} store={store} />
        )}
      </div>
      {picked && <div style={{ width: 1, flexShrink: 0, backgroundColor: colors.hairline }} />}
      {picked && (
        <div testId="pane-detail" style={{ display: 'flex', flexDirection: 'column', ...fill, flexGrow: 5 }}>
          <CommitView state={state} store={store} split={split} onSplit={toggleSplit} onSend={message => send.ask(message)} />
        </div>
      )}
      {choosing && <ScopeBox listed={state.listed} scope={state.scope} onPick={scope => void store.show(scope)} onClose={() => setChoosing(false)} />}
      {send.box}
      {help && <KeysBox onClose={() => setHelp(false)} />}
    </Panes>
  )
}
