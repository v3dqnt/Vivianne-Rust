// The picked file's diff, or the words that say why there is none. For a file of the working tree it carries the
// review's findings under their lines, a mark for viewed, and the way to ask Vivianne about a line.
import { useMemo } from 'react'
import type { Message } from '../../bridge'
import { DiffBar } from '../../ui/DiffBar'
import { startsFolded, step } from '../../ui/diffFiles'
import { findingId, FindingCard } from '../../ui/findings'
import { placeFindings, visibleLines } from '../../ui/findingPlace'
import { NoteBox } from '../../ui/note'
import { fill } from '../../ui/layout'
import { Nothing } from '../../ui/panes'
import { Patch, type PatchExtras } from '../../ui/patch'
import { Text } from '../../ui/text'
import { outOfDate } from './ready'
import { isViewedNow } from './Review'
import { keyOf, type ChangesState, type ChangesStore } from './store'

export function Detail({ state, store, split, onSplit, onSend }: { state: ChangesState; store: ChangesStore; split: boolean; onSplit: () => void; onSend: (message: Message) => void }) {
  const { picked, diff } = state
  const work = state.view?.work ?? []
  const path = picked?.of === 'work' ? picked.path : null
  const found = state.pane?.found
  const patch = diff && 'patch' in diff ? diff.patch : ''
  const lines = useMemo(() => visibleLines(patch), [patch])
  const placement = useMemo(
    () => placeFindings(
      (found?.findings ?? []).filter(finding => !state.dismissed.includes(findingId(finding))),
      work.map(file => file.path),
      file => lines.get(file),
    ),
    [found, state.dismissed, work, lines],
  )
  const outNow = outOfDate(state.pane, state.inspect)
  const outKey = outNow.join('\n')
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const out = useMemo(() => outNow, [outKey])
  const card = (at: number, flush = false) => {
    const finding = found?.findings[at]
    if (!finding) return null
    const id = findingId(finding)
    return (
      <FindingCard
        key={at}
        id={`d${at}`}
        flush={flush}
        finding={finding}
        old={!!finding.path && out.includes(finding.path)}
        onFix={() => void store.fixMessage([id]).then(message => message && onSend(message))}
        onDismiss={() => store.dismiss(id)}
      />
    )
  }
  const asking = state.asking
  const extras: PatchExtras = useMemo(
    () => ({
      split,
      onSplit,
      folded: startsFolded,
      flush: true,
      under: (file, line) => {
        const here = placement.onLine.get(`${file}:${line.now}`)
        const ask = asking && asking.path === file && asking.line === line.now ? asking : null
        if (!here && !ask) return null
        return (
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            {here?.map(entry => card(entry.index, true))}
            {ask && <AskBox ask={ask} store={store} onSend={onSend} />}
          </div>
        )
      },
      afterFile: file => {
        const there = placement.onFile.get(file)
        return there && there.length > 0 ? <>{there.map(entry => card(entry.index, true))}</> : null
      },
      onPick: path ? (file, line) => store.askAbout(file, line.now ?? 0, line.text) : undefined,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [placement, asking, split, path, state.dismissed, out],
  )
  const quiet = !picked ? 'Pick a file to see what changed.' : !diff ? 'Reading…' : 'note' in diff ? diff.note : null
  if (!picked || quiet !== null) {
    return (
      <div testId="diff-note" style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
        <Nothing title={quiet ?? ''} />
      </div>
    )
  }
  const names = work.map(file => file.path)
  const at = path ? names.indexOf(path) : -1
  const marks = state.inspect?.marks
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, paddingTop: 8, paddingBottom: 8 }}>
      {path && (
        <DiffBar
          position={at >= 0 ? `${at + 1} of ${names.length}` : undefined}
          onPrevious={() => store.pick({ of: 'work', path: step(names, path, -1) ?? path })}
          onNext={() => store.pick({ of: 'work', path: step(names, path, 1) ?? path })}
          split={split}
          onSplit={onSplit}
          tick={marks && marks[path] !== undefined ? { on: isViewedNow(state, path), onToggle: () => store.toggleViewed(path) } : undefined}
        />
      )}
      {path && placement.general.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0, paddingLeft: 16, paddingRight: 12, paddingBottom: 8 }}>
          <Text size="xs" tone="muted">The review's findings that point at no line of a changed file:</Text>
          {placement.general.map(entry => card(entry.index))}
        </div>
      )}
      {diff && 'patch' in diff && <Patch key={keyOf(picked)} testId="diff" patch={diff.patch} scroll extras={path ? extras : undefined} />}
    </div>
  )
}

/** Asking about one line: a note in the box the chat's is, and the press that puts the question in front of Vivianne. */
function AskBox({ ask, store, onSend }: { ask: NonNullable<ChangesState['asking']>; store: ChangesStore; onSend: (message: Message) => void }) {
  return (
    <div testId="ask-box" style={{ display: 'flex', flexDirection: 'column' }}>
      <NoteBox
        testId="ask-note"
        about={`Ask Vivianne about ${ask.path}, line ${ask.line}. Nothing is sent until you choose where.`}
        label="Your question"
        placeholder="What do you want to know or change here?"
        action="Send to Vivianne…"
        sendId="ask-send"
        cancelId="ask-cancel"
        value={ask.note}
        onChange={store.typeNote}
        onSend={() => void store.askMessage().then(message => message && onSend(message))}
        onCancel={store.cancelAsk}
      />
    </div>
  )
}
