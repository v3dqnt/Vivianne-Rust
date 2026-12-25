// The Feed: the story of the project, newest first, on the page as the rest of it is: no card. An entry says who asked,
// what was asked, what changed, and what became of it (still loose, committed, in a pull request). Its mark and its first
// line start 16 in, its words and its files line up under the title. Only this computer's record is read here; the same
// entries will take other people's moments once the service carries them.
import type { ReactNode } from 'react'
import type { CommitRow, HistoryRow, MomentRow } from '../../bridge'
import { PressButton } from '../../ui/button'
import { type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Mark as Square, TINT } from '../settings/List'
import { Counts, FileRow, Item } from './parts'
import { keyOf, type ChangesState, type ChangesStore } from './store'

type Shared = { state: ChangesState; store: ChangesStore }

const SHOWN = 5
const count = (n: number) => (n === 1 ? '1 file' : `${n} files`)
/** Where an entry's words and files start: under the mark and its gap. */
const UNDER = 32

function Entry({ testId, icon, tint, who, when, title, children, files }: {
  testId: string
  icon: IconName
  tint: string
  who: string
  when: string
  title: string
  /** Badges and the press that opens it, under the title. */
  children?: ReactNode
  /** Rows of files, under all that. */
  files?: ReactNode
}) {
  return (
    <>
      <Item>
        <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 8, paddingTop: 14, paddingBottom: 2 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <Square icon={icon} color={tint} />
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
              <Text size="xs" tone="subtle" oneLine>{`${who} · ${when}`}</Text>
            </div>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: UNDER }}>
            <Text weight={600}>{title}</Text>
            {children}
          </div>
        </div>
      </Item>
      {files}
    </>
  )
}

/** A short fact about an entry, as the design's badge: `surface-2`, full corners, words. */
function Stage({ label, tone }: { label: string; tone?: 'ink' | 'accent' | 'subtle' }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: 10, backgroundColor: colors.surface2 }}>
      <Text size="xs" tone={tone === 'accent' ? 'accent' : tone === 'subtle' ? 'subtle' : 'muted'}>{label}</Text>
    </div>
  )
}

/** A quiet press under an entry: its words, not its edge, line up with the title. */
function Press({ testId, onPress, children }: { testId: string; onPress: () => void; children: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', marginLeft: -10 }}>
      <PressButton testId={testId} kind="quiet" onPress={onPress}>{children}</PressButton>
    </div>
  )
}

function Moment({ moment, state, store }: Shared & { moment: MomentRow }) {
  const key = `moment-${moment.id}`
  const all = state.open[`${key}-all`] ?? false
  const picked = state.picked ? keyOf(state.picked) : null
  const shown = all ? moment.files : moment.files.slice(0, SHOWN)
  const by = moment.thread ? 'Your agent' : 'Outside the app'
  return (
    <Entry
      testId={`feed-${key}`}
      icon={moment.thread ? 'bot' : 'pencil'}
      tint={moment.thread ? TINT.indigo : TINT.grey}
      who={by}
      when={moment.when}
      title={moment.title}
      files={
        <>
          {shown.map(file => (
            <FileRow
              key={file.path}
              testId={`${key}-${file.path}`}
              indent={UNDER}
              mark={file.mark}
              path={file.path}
              note={file.found ? 'found' : undefined}
              selected={picked === `${key}-${file.path}`}
              onPress={() => store.pick({ of: 'moment', moment: moment.id, path: file.path })}
            />
          ))}
          {moment.files.length > SHOWN && (
            <Item indent={UNDER - 10}>
              <div style={{ display: 'flex', flexDirection: 'row' }}>
                <PressButton testId={`${key}-more`} kind="quiet" onPress={() => store.toggle(`${key}-all`)}>
                  {all ? 'Show fewer' : `Show ${moment.files.length - SHOWN} more`}
                </PressButton>
              </div>
            </Item>
          )}
        </>
      }
    >
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
        <Stage label={count(moment.files.length)} />
        {moment.thread && <Stage label="Asked in a chat" tone="subtle" />}
      </div>
    </Entry>
  )
}

function Commit({ commit, state, store }: Shared & { commit: CommitRow }) {
  const key = `commit-${commit.hash}`
  const open = state.open[key] ?? false
  const picked = state.picked ? keyOf(state.picked) : null
  const merged = commit.merge || commit.pull !== null
  return (
    <Entry
      testId={`feed-${key}`}
      icon="git"
      tint={merged ? TINT.green : TINT.blue}
      who={commit.author}
      when={commit.when}
      title={commit.subject}
      files={open && (state.files[commit.hash] ?? []).map(file => (
        <FileRow
          key={file.path}
          testId={`file-${commit.hash}-${file.path}`}
          indent={UNDER}
          mark={file.mark}
          path={file.path}
          added={file.added}
          removed={file.removed}
          selected={picked === `file-${commit.hash}-${file.path}`}
          onPress={() => store.pick({ of: 'commit', hash: commit.hash, path: file.path })}
        />
      ))}
    >
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
        <Stage label={merged ? 'Merged' : 'Committed'} tone="accent" />
        <Stage label={commit.hash.slice(0, 7)} tone="subtle" />
        {commit.files !== null && <Stage label={count(commit.files)} tone="subtle" />}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Counts added={commit.added} removed={commit.removed} />
      </div>
      <Press testId={key} onPress={() => void store.toggleCommit(commit.hash)}>{open ? 'Hide files' : 'Show files'}</Press>
    </Entry>
  )
}

function Row({ row, state, store, onOpenPull }: Shared & { row: HistoryRow; onOpenPull: (number: number) => void }) {
  if (row.kind === 'moment') return <Moment moment={row} state={state} store={store} />
  if (row.kind === 'commit') return <Commit commit={row} state={state} store={store} />
  const more = row.members.length + row.hidden
  return (
    <Entry testId={`feed-pull-${row.number}`} icon="reviews" tint={TINT.orange} who={row.head.author} when={row.head.when} title={`Pull request #${row.number} · ${row.title}`}>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
        <Stage label="In review" tone="accent" />
        <Stage label={more === 0 ? '1 commit' : `${more + 1} commits`} tone="subtle" />
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Counts added={row.head.added} removed={row.head.removed} />
      </div>
      <Press testId={`open-pull-${row.number}`} onPress={() => onOpenPull(row.number)}>{`Open pull request #${row.number}`}</Press>
    </Entry>
  )
}

export function Feed({ state, store, onOpenPull }: Shared & { onOpenPull: (number: number) => void }) {
  const view = state.view
  if (!view) return <Item><div style={{ display: 'flex', paddingLeft: 8, paddingTop: 8 }}><Text tone="subtle">Reading the history…</Text></div></Item>
  return (
    <>
      {view.unreadable && <Item><div style={{ display: 'flex', paddingLeft: 8, paddingTop: 8 }}><Text tone="danger">{view.unreadable}</Text></div></Item>}
      {view.rows.length === 0 && (
        <Item><div style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 8, paddingTop: 12 }}><Text tone="subtle">Nothing has happened here yet. Ask an agent for a change and it shows up here.</Text></div></Item>
      )}
      {view.rows.map(row => (
        <Row key={row.kind === 'moment' ? `m${row.id}` : row.kind === 'commit' ? row.hash : `p${row.number}`} row={row} state={state} store={store} onOpenPull={onOpenPull} />
      ))}
    </>
  )
}
