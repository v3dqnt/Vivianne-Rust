// The Feed: the story of the project as cards, newest first. A card says who asked, what was asked, what changed,
// and what became of it (still loose, committed, in a pull request). Only this computer's record is read here; the
// same cards will take other people's moments once the service carries them.
import type { CommitRow, HistoryRow, MomentRow } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Mark as Square, TINT } from '../settings/List'
import { Counts, FileRow, Item } from './parts'
import { keyOf, type ChangesState, type ChangesStore } from './store'

type Shared = { state: ChangesState; store: ChangesStore }

const SHOWN = 5
const count = (n: number) => (n === 1 ? '1 file' : `${n} files`)

function Card({ testId, icon, tint, who, when, title, children }: {
  testId: string
  icon: IconName
  tint: string
  who: string
  when: string
  title: string
  children?: React.ReactNode
}) {
  const { colors } = useLook()
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8, padding: 12, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Square icon={icon} color={tint} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text size="xs" tone="subtle" oneLine>{`${who} · ${when}`}</Text>
        </div>
      </div>
      <Text weight={600}>{title}</Text>
      {children}
    </div>
  )
}

function Stage({ label, tone }: { label: string; tone?: 'ink' | 'accent' | 'subtle' }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: 10, backgroundColor: colors.surface3 }}>
      <Text size="xs" tone={tone === 'accent' ? 'accent' : tone === 'subtle' ? 'subtle' : 'muted'}>{label}</Text>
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
    <Card testId={`feed-${key}`} icon={moment.thread ? 'bot' : 'pencil'} tint={moment.thread ? TINT.indigo : TINT.grey} who={by} when={moment.when} title={moment.title}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        <Stage label={count(moment.files.length)} />
        {moment.thread && <Stage label="Asked in a chat" tone="subtle" />}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', marginLeft: -8, marginRight: -8 }}>
        {shown.map(file => (
          <FileRow
            key={file.path}
            testId={`${key}-${file.path}`}
            mark={file.mark}
            path={file.path}
            note={file.found ? 'found' : undefined}
            selected={picked === `${key}-${file.path}`}
            onPress={() => store.pick({ of: 'moment', moment: moment.id, path: file.path })}
          />
        ))}
        {moment.files.length > SHOWN && (
          <Item>
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId={`${key}-more`} kind="quiet" onPress={() => store.toggle(`${key}-all`)}>
                {all ? 'Show fewer' : `Show ${moment.files.length - SHOWN} more`}
              </PressButton>
            </div>
          </Item>
        )}
      </div>
    </Card>
  )
}

function Commit({ commit, state, store }: Shared & { commit: CommitRow }) {
  const key = `commit-${commit.hash}`
  const open = state.open[key] ?? false
  const picked = state.picked ? keyOf(state.picked) : null
  const merged = commit.merge || commit.pull !== null
  return (
    <Card testId={`feed-${key}`} icon="git" tint={merged ? TINT.green : TINT.blue} who={commit.author} when={commit.when} title={commit.subject}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        <Stage label={merged ? 'Merged' : 'Committed'} tone="accent" />
        <Stage label={commit.hash.slice(0, 7)} tone="subtle" />
        {commit.files !== null && <Stage label={count(commit.files)} tone="subtle" />}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Counts added={commit.added} removed={commit.removed} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId={key} kind="quiet" onPress={() => void store.toggleCommit(commit.hash)}>{open ? 'Hide files' : 'Show files'}</PressButton>
      </div>
      {open && (
        <div style={{ display: 'flex', flexDirection: 'column', marginLeft: -8, marginRight: -8 }}>
          {(state.files[commit.hash] ?? []).map(file => (
            <FileRow
              key={file.path}
              testId={`file-${commit.hash}-${file.path}`}
              mark={file.mark}
              path={file.path}
              added={file.added}
              removed={file.removed}
              selected={picked === `file-${commit.hash}-${file.path}`}
              onPress={() => store.pick({ of: 'commit', hash: commit.hash, path: file.path })}
            />
          ))}
        </div>
      )}
    </Card>
  )
}

function Entry({ row, state, store, onOpenPull }: Shared & { row: HistoryRow; onOpenPull: (number: number) => void }) {
  if (row.kind === 'moment') return <Moment moment={row} state={state} store={store} />
  if (row.kind === 'commit') return <Commit commit={row} state={state} store={store} />
  const more = row.members.length + row.hidden
  return (
    <Card testId={`feed-pull-${row.number}`} icon="reviews" tint={TINT.orange} who={row.head.author} when={row.head.when} title={`Pull request #${row.number} · ${row.title}`}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        <Stage label="In review" tone="accent" />
        <Stage label={more === 0 ? '1 commit' : `${more + 1} commits`} tone="subtle" />
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Counts added={row.head.added} removed={row.head.removed} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId={`open-pull-${row.number}`} kind="quiet" onPress={() => onOpenPull(row.number)}>{`Open pull request #${row.number}`}</PressButton>
      </div>
    </Card>
  )
}

export function Feed({ state, store, onOpenPull }: Shared & { onOpenPull: (number: number) => void }) {
  const view = state.view
  if (!view) return <Item><div style={{ display: 'flex', padding: 8 }}><Text tone="subtle">Reading the history…</Text></div></Item>
  return (
    <>
      {view.unreadable && <Item><Text tone="danger">{view.unreadable}</Text></Item>}
      {view.rows.length === 0 && (
        <Item><div style={{ display: 'flex', padding: 8 }}><Text tone="subtle">Nothing has happened here yet. Ask an agent for a change and it shows up here.</Text></div></Item>
      )}
      {view.rows.map(row => (
        <div key={row.kind === 'moment' ? `m${row.id}` : row.kind === 'commit' ? row.hash : `p${row.number}`} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}>
          <Entry row={row} state={state} store={store} onOpenPull={onOpenPull} />
        </div>
      ))}
    </>
  )
}

