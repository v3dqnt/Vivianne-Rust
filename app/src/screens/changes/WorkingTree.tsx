// What is changed and not committed. The page's question is "is this ready to commit?", so the section opens with the
// answer (what stands in the way, if anything), then the one Commit and the review beside it, and the files under them.
// Moves on every file at once are in a menu; moves on one file are icons on its row.
import type { WorkFile } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { Checkbox } from '../../ui/controls'
import { countViewed, matchesFilter, viewedWords } from '../../ui/diffFiles'
import { Field } from '../../ui/field'
import { Menu } from '../../ui/menu'
import { Text } from '../../ui/text'
import { Counts, FileRow, Item } from './parts'
import { Findings, isViewedNow, Ready } from './Review'
import type { ChangesState, ChangesStore } from './store'
import type { Message } from '../../bridge'

/** A rename is two names, and Rust moves both. */
const paths = (files: WorkFile[]) => files.map(file => file.path)
const files = (count: number) => (count === 1 ? '1 file' : `${count} files`)

export function WorkingTree({ state, store, focusFilter, onSend }: { state: ChangesState; store: ChangesStore; focusFilter: { current: (() => void) | null }; onSend: (message: Message) => void }) {
  const view = state.view
  if (!view || (view.work.length === 0 && !view.workError)) return null
  const work = view.work
  const shown = work.filter(file => matchesFilter(file.path, state.filter))
  const staged = work.filter(file => file.staged)
  const unstaged = work.filter(file => file.unstaged && file.mark !== 'U')
  const conflicts = work.filter(file => file.mark === 'U').length
  const sum = (pick: (file: WorkFile) => number | null) => work.reduce((total, file) => total + (pick(file) ?? 0), 0)
  const picked = state.picked?.of === 'work' ? state.picked.path : null
  const marks = state.inspect?.marks
  const viewed = marks ? countViewed(state.viewed, marks) : null
  const running = !!state.pane?.running
  const reviewLabel = running ? 'Reviewing…' : state.ticked.length > 0 ? `Review ${state.ticked.length} ticked` : 'Review changes'
  return (
    <>
      <Item>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12, paddingLeft: 8, paddingRight: 4, paddingTop: 12, paddingBottom: 8 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <Text size="xs" weight={600} tone="muted">Working tree</Text>
            <Text size="xs" tone="subtle">{state.busy ? `${state.busy}…` : files(work.length)}</Text>
            <Counts added={sum(file => file.added)} removed={sum(file => file.removed)} />
          </div>
          <Ready state={state} />
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
            {work.length > 0 && conflicts === 0 && (
              <PressButton testId="commit-open" kind="primary" onPress={store.openCommit}>
                {staged.length > 0 ? `Commit staged (${staged.length})` : `Commit all (${work.length})`}
              </PressButton>
            )}
            {work.length > 0 && <PressButton testId="review-open" onPress={() => void store.startReview()}>{reviewLabel}</PressButton>}
            <Menu
              align="start"
              entries={[
                ...(unstaged.length > 0 ? [{ id: 'stage-all', label: 'Stage all', onPress: () => void store.stage(paths(unstaged)) }] : []),
                ...(staged.length > 0 ? [{ id: 'unstage-all', label: 'Unstage all', onPress: () => void store.unstage(paths(staged)) }] : []),
                ...(work.length > 0 ? [{ id: 'discard-all', label: 'Discard all…', onPress: () => store.askDiscard(paths(work)) }] : []),
              ]}
              trigger={(press, open) => <IconButton testId="tree-more" icon="more" label="More moves on all the files" selected={open} onPress={press} />}
            />
          </div>
          {state.pane && !state.pane.reviewerChosen && <Text size="xs" tone="subtle">To review, choose a reviewer model in Settings, under Source control.</Text>}
          {conflicts > 0 && <Text size="xs" tone="subtle">{`${conflicts === 1 ? '1 conflict' : `${conflicts} conflicts`} to resolve before committing.`}</Text>}
          {view.workError && <Text tone="danger">{view.workError}</Text>}
        </div>
      </Item>
      <Item>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, paddingLeft: 8, paddingRight: 4, paddingTop: 8, paddingBottom: 6 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <Text size="xs" weight={600} tone="muted">Files</Text>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }} />
            {viewed !== null && <Text testId="viewed-count" size="xs" tone="subtle">{viewedWords(viewed, Object.keys(marks ?? {}).filter(path => work.some(file => file.path === path)).length)}</Text>}
          </div>
          <Field testId="file-filter" label="Filter files" placeholder="Filter files  ( / )" value={state.filter} onChange={store.find} focus={focusFilter} />
        </div>
      </Item>
      {shown.length === 0 && <Item><div style={{ display: 'flex', paddingLeft: 8, paddingTop: 4, paddingBottom: 4 }}><Text tone="subtle">No file matches.</Text></div></Item>}
      {shown.map(file => {
        const ticked = state.ticked.includes(file.path)
        const done = isViewedNow(state, file.path)
        return (
          <FileRow
            key={file.path}
            testId={`work-${file.path}`}
            mark={file.mark}
            path={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}
            selected={picked === file.path}
            onPress={() => store.pick({ of: 'work', path: file.path })}
            note={[file.staged ? (file.unstaged ? 'part staged' : 'staged') : '', done ? 'viewed' : '', ticked ? 'to review' : ''].filter(Boolean).join(' · ') || undefined}
            added={file.added}
            removed={file.removed}
            lead={<Checkbox testId={`tick-${file.path}`} on={ticked} label={`${ticked ? 'Leave out of' : 'Add to'} the review: ${file.path}`} onChange={() => store.tickFile(file.path)} />}
            end={
              <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0 }}>
                {file.unstaged && file.mark !== 'U' && <IconButton testId={`stage-${file.path}`} icon="plus" label={`Stage ${file.path}`} box={24} glyph={14} onPress={() => void store.stage([file.path])} />}
                {file.staged && !file.unstaged && <IconButton testId={`unstage-${file.path}`} icon="minus" label={`Unstage ${file.path}`} box={24} glyph={14} onPress={() => void store.unstage([file.path])} />}
                <IconButton testId={`discard-${file.path}`} icon="rewind" label={`Discard the changes to ${file.path}`} box={24} glyph={14} onPress={() => store.askDiscard([file.path])} />
              </div>
            }
          />
        )
      })}
      {(state.pane?.found || state.pane?.running || state.reviewProblem) && <Findings state={state} store={store} onSend={onSend} />}
      <div style={{ display: 'flex', width: '100%', height: 20 }} />
    </>
  )
}
