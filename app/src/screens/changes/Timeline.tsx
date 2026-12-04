// The agent's edit moments and the repository's commits, newest first and in one list.
import type { CommitRow, HistoryRow, MomentRow } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Counts, FileRow, Head } from './parts'
import { keyOf, type ChangesState, type ChangesStore } from './store'

type Shared = { state: ChangesState; store: ChangesStore }

const count = (files: number) => (files === 1 ? '1 file' : `${files} files`)

function Moment({ moment, state, store }: Shared & { moment: MomentRow }) {
  const key = `moment-${moment.id}`
  const open = state.open[key] ?? false
  const picked = state.picked ? keyOf(state.picked) : null
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <Head testId={key} open={open} title={moment.title} under={`${moment.when} · ${count(moment.files.length)}`} quiet={!moment.thread} onPress={() => store.toggle(key)} />
      {open && moment.files.map(file => (
        <FileRow
          key={file.path}
          testId={`${key}-${file.path}`}
          indent={20}
          mark={file.mark}
          path={file.path}
          note={file.found ? 'found' : undefined}
          selected={picked === `${key}-${file.path}`}
          onPress={() => store.pick({ of: 'moment', moment: moment.id, path: file.path })}
        />
      ))}
    </div>
  )
}

function Commit({ commit, state, store, indent = 0 }: Shared & { commit: CommitRow; indent?: number }) {
  const { colors } = useLook()
  const key = `commit-${commit.hash}`
  const open = state.open[key] ?? false
  const picked = state.picked ? keyOf(state.picked) : null
  const under = [commit.hash.slice(0, 7), commit.author, commit.when, commit.files === null ? '' : count(commit.files)]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: indent }}>
      <Head testId={key} open={open} title={commit.subject} under={under.filter(Boolean).join(' · ')} onPress={() => void store.toggleCommit(commit.hash)}>
        {commit.merge && <text style={{ color: colors.inkSubtle, fontSize: 11 }}>Merge</text>}
        {commit.pull !== null && !commit.merge && <text style={{ color: colors.inkSubtle, fontSize: 11 }}>{`PR #${commit.pull}`}</text>}
        <Counts added={commit.added} removed={commit.removed} />
      </Head>
      {open && (state.files[commit.hash] ?? []).map(file => (
        <FileRow
          key={file.path}
          testId={`file-${commit.hash}-${file.path}`}
          indent={20}
          mark={file.mark}
          path={file.path}
          added={file.added}
          removed={file.removed}
          selected={picked === `file-${commit.hash}-${file.path}`}
          onPress={() => store.pick({ of: 'commit', hash: commit.hash, path: file.path })}
        />
      ))}
    </div>
  )
}

function Entry({ row, state, store, onOpenPull }: Shared & { row: HistoryRow; onOpenPull: (number: number) => void }) {
  if (row.kind === 'moment') return <Moment moment={row} state={state} store={store} />
  if (row.kind === 'commit') return <Commit commit={row} state={state} store={store} />
  const key = `pull-${row.number}`
  const open = state.open[key] ?? false
  const title = `Pull request #${row.number} · ${row.title}`
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <Head testId={key} open={open} title={title} under={`${row.head.when} · ${count(row.head.files ?? 0)}`} onPress={() => store.toggle(key)}>
        <Counts added={row.head.added} removed={row.head.removed} />
      </Head>
      {open && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 20 }}>
          <div style={{ display: 'flex', flexDirection: 'row', paddingBottom: 2 }}>
            <PressButton testId={`open-pull-${row.number}`} kind="quiet" onPress={() => onOpenPull(row.number)}>{`Open pull request #${row.number}`}</PressButton>
          </div>
          {row.members.map(commit => <Commit key={commit.hash} commit={commit} state={state} store={store} />)}
          {row.hidden > 0 && <Text size="xs" tone="subtle">{`${row.hidden} more commits not shown`}</Text>}
          <Commit commit={row.head} state={state} store={store} />
        </div>
      )}
    </div>
  )
}

export function Timeline({ state, store, onOpenPull }: Shared & { onOpenPull: (number: number) => void }) {
  const view = state.view
  if (!view) return <div style={{ display: 'flex', padding: 8 }}><Text tone="subtle">Reading the history…</Text></div>
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
      {view.unreadable && <Text tone="danger">{view.unreadable}</Text>}
      {view.noMoments && <div style={{ display: 'flex', padding: 8 }}><Text tone="subtle">Nothing has changed since this history started.</Text></div>}
      {view.rows.map(row => (
        <Entry
          key={row.kind === 'moment' ? `m${row.id}` : row.kind === 'commit' ? row.hash : `p${row.number}`}
          row={row}
          state={state}
          store={store}
          onOpenPull={onOpenPull}
        />
      ))}
      {view.noCommits && view.work.length === 0 && !view.workError && <div style={{ display: 'flex', padding: 8 }}><Text tone="subtle">No commits, or not a git repository.</Text></div>}
    </div>
  )
}
