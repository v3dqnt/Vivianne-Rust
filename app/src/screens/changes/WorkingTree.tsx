// What is changed and not committed, a file at a time, with the moves on files and the commit.
import type { WorkFile } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Counts, FileRow, Item } from './parts'
import type { ChangesState, ChangesStore } from './store'

/** A rename is two names, and Rust moves both. */
const paths = (files: WorkFile[]) => files.map(file => file.path)
const files = (count: number) => (count === 1 ? '1 file' : `${count} files`)

export function WorkingTree({ state, store }: { state: ChangesState; store: ChangesStore }) {
  const { colors } = useLook()
  const view = state.view
  if (!view || (view.work.length === 0 && !view.workError)) return null
  const work = view.work
  const staged = work.filter(file => file.staged)
  const unstaged = work.filter(file => file.unstaged && file.mark !== 'U')
  const conflicts = work.filter(file => file.mark === 'U').length
  const sum = (pick: (file: WorkFile) => number | null) => work.reduce((total, file) => total + (pick(file) ?? 0), 0)
  const picked = state.picked?.of === 'work' ? state.picked.path : null
  return (
    <>
      <Item>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 8, paddingTop: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <Text weight={600}>Working tree</Text>
          <Text size="xs" tone="subtle">{state.busy ? `${state.busy}…` : files(work.length)}</Text>
          <Counts added={sum(file => file.added)} removed={sum(file => file.removed)} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
          {unstaged.length > 0 && <PressButton testId="stage-all" onPress={() => void store.stage(paths(unstaged))}>Stage all</PressButton>}
          {staged.length > 0 && <PressButton testId="unstage-all" onPress={() => void store.unstage(paths(staged))}>Unstage all</PressButton>}
          {work.length > 0 && <PressButton testId="discard-all" onPress={() => store.askDiscard(paths(work))}>Discard all</PressButton>}
          {work.length > 0 && conflicts === 0 && (
            <PressButton testId="commit-open" kind="primary" onPress={store.openCommit}>
              {staged.length > 0 ? `Commit staged (${staged.length})` : `Commit all (${work.length})`}
            </PressButton>
          )}
        </div>
        {conflicts > 0 && <Text size="xs" tone="subtle">{`${conflicts === 1 ? '1 conflict' : `${conflicts} conflicts`} to resolve before committing.`}</Text>}
        {view.workError && <Text tone="danger">{view.workError}</Text>}
      </div>
      </Item>
      {work.map(file => (
        <FileRow
          key={file.path}
          testId={`work-${file.path}`}
          mark={file.mark}
          path={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}
          selected={picked === file.path}
          onPress={() => store.pick({ of: 'work', path: file.path })}
          note={file.staged ? (file.unstaged ? 'part staged' : 'staged') : undefined}
          added={file.added}
          removed={file.removed}
          end={
            <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0 }}>
              {file.unstaged && file.mark !== 'U' && (
                <PressButton testId={`stage-${file.path}`} kind="quiet" label={`Stage ${file.path}`} onPress={() => void store.stage([file.path])}>Stage</PressButton>
              )}
              {file.staged && !file.unstaged && (
                <PressButton testId={`unstage-${file.path}`} kind="quiet" label={`Unstage ${file.path}`} onPress={() => void store.unstage([file.path])}>Unstage</PressButton>
              )}
              <PressButton testId={`discard-${file.path}`} kind="quiet" label={`Discard the changes to ${file.path}`} onPress={() => store.askDiscard([file.path])}>Discard</PressButton>
            </div>
          }
        />
      ))}
      <div style={{ display: 'flex', width: '100%', paddingTop: 8, paddingBottom: 8 }}>
        <div style={{ display: 'flex', width: '100%', height: 1, backgroundColor: colors.hairline }} />
      </div>
    </>
  )
}
