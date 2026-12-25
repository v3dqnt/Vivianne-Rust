// What a pull request holds: the conversation, the changed files and the checks. Nothing here is a card: comments are
// words under their author's line, a file is its header and its diff, a check is a line.
import { useMemo } from 'react'
import { TYPE } from '../../ui/typeset'
import type { Message, PullDetail } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { Checkbox } from '../../ui/controls'
import { fingerprint, matchesFilter, startsFolded } from '../../ui/diffFiles'
import { FindingCard, findingId } from '../../ui/findings'
import { placeFindings, visibleLines } from '../../ui/findingPlace'
import { Icon } from '../../ui/icon'
import { safeLink } from '../../ui/links'
import { NoteBox } from '../../ui/note'
import { WriteBox } from '../../ui/panes'
import { Patch, type PatchExtras } from '../../ui/patch'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Comment } from './parts'
import type { Pending, ReviewsState, ReviewsStore } from './store'

type Shared = { detail: PullDetail; state: ReviewsState; store: ReviewsStore }

export function Conversation({ detail, state, store, onSend }: Shared & { onSend?: (message: Message) => void }) {
  const { reviews } = detail
  return (
    <>
      {reviews.problem && <Text tone="danger">{reviews.problem}</Text>}
      {reviews.rows.map(said => (
        <div key={said.id} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingTop: 4 }}>
          <Comment who={said.who} when={said.when} text={said.text} />
          {onSend && said.text.trim() && (
            // The quiet button keeps its 10 of padding: drawn 10 left, its words line up with the comment's.
            <div style={{ display: 'flex', flexDirection: 'row', marginLeft: -10 }}>
              <PressButton testId={`said-send-${said.id}`} kind="quiet" label={`Send ${said.who}'s comment to Vivianne`} onPress={() => void store.saidMessage(said.who, said.text).then(message => message && onSend(message))}>Send to Vivianne</PressButton>
            </div>
          )}
        </div>
      ))}
      <WriteBox testId="comment-box" send="comment-send" label="Comment" placeholder="Leave a comment" action="Comment" value={state.draft} rows={2} onChange={store.type} onSend={store.comment} />
    </>
  )
}

/** A pull request of a few small files opens them all; a big one starts shut, and so do lock and generated files. */
const startsOpen = (file: { name: string; diff: string | null }, count: number) => count <= 8 && !startsFolded(file.name) && (file.diff?.split('\n').length ?? 0) <= 400

/** A comment held for the review, drawn under its line as a band the width of the diff. */
function PendingCard({ comment, onRemove }: { comment: Pending; onRemove: () => void }) {
  const { colors } = useLook()
  return (
    <div testId="pending-card" style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4, paddingLeft: 16, paddingRight: 12, paddingTop: 10, paddingBottom: 10, backgroundColor: colors.surface1 }}>
      <Text size="xs" tone="muted">Pending: held here until you submit the review</Text>
      <Text>{comment.body}</Text>
      <div style={{ display: 'flex', flexDirection: 'row' }}><PressButton testId="pending-remove" label={`Remove your pending comment on ${comment.path} line ${comment.line}`} onPress={onRemove}>Remove</PressButton></div>
    </div>
  )
}

/** Writing a comment on one line, in the box the chat's message box is. */
function LineBox({ ask, store }: { ask: NonNullable<ReviewsState['asking']>; store: ReviewsStore }) {
  return (
    <div testId="line-box" style={{ display: 'flex', flexDirection: 'column' }}>
      <NoteBox
        testId="line-note"
        about={`Comment on ${ask.path}, line ${ask.line}. It is held here until you submit the review.`}
        label="Your comment"
        placeholder="Leave a comment on this line"
        action="Add to review"
        sendId="line-hold"
        cancelId="line-cancel"
        value={ask.note}
        onChange={store.typeLine}
        onSend={store.holdLine}
        onCancel={store.cancelLine}
      />
    </div>
  )
}

/** The status word and the viewed tick at the end of a file's header. */
function FileEnd({ name, status, diff, done, store }: { name: string; status: string; diff: string | null; done: boolean; store: ReviewsStore }) {
  return (
    <>
      <Text size="xs" tone="subtle">{status}</Text>
      {diff && <Checkbox testId={`viewed-${name}`} on={done} text="Viewed" label={done ? `Take the viewed mark off ${name}` : `Mark ${name} viewed`} onChange={() => store.toggleViewed(name, diff)} />}
    </>
  )
}

function FileDiff({ file, status, open, done, state, store, split, onSplit, onSend }: { file: { name: string; diff: string }; status: string; open: boolean; done: boolean; state: ReviewsState; store: ReviewsStore; split: boolean; onSplit: () => void; onSend: (message: Message) => void }) {
  const found = state.pane && 'value' in state.pane ? state.pane.value.found : null
  const lines = useMemo(() => visibleLines(file.diff), [file.diff])
  const placement = useMemo(
    () => placeFindings((found?.findings ?? []).filter(finding => !state.dismissed.includes(findingId(finding))), [file.name], () => lines.get(file.name)),
    [found, state.dismissed, file.name, lines],
  )
  const asking = state.asking?.path === file.name ? state.asking : null
  const held = state.pending.comments
  const extras: PatchExtras = useMemo(() => {
    const card = (at: number) => {
      const finding = found?.findings[at]
      if (!finding) return null
      return (
        <FindingCard
          key={at}
          id={`${file.name}-${at}`}
          flush
          finding={finding}
          old={!!found?.stale}
          onFix={() => void store.fixMessage([findingId(finding)]).then(message => message && onSend(message))}
          onDismiss={() => store.dismiss(findingId(finding))}
        />
      )
    }
    return {
      split,
      onSplit,
      flush: true,
      open: () => open,
      onToggle: () => store.toggleFile(file.name),
      headerEnd: () => <FileEnd name={file.name} status={status} diff={file.diff} done={done} store={store} />,
      onPick: (path, line) => void (line.now !== undefined && store.askLine(path, line.now)),
      under: (path, line) => {
        const here = placement.onLine.get(`${path}:${line.now}`)
        const mine = held.map((comment, at) => ({ comment, at })).filter(({ comment }) => comment.path === path && comment.line === line.now)
        const ask = asking && asking.line === line.now ? asking : null
        if (!here && mine.length === 0 && !ask) return null
        return (
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            {here?.map(entry => card(entry.index))}
            {mine.map(({ comment, at }) => <PendingCard key={at} comment={comment} onRemove={() => store.removePending(at)} />)}
            {ask && <LineBox ask={ask} store={store} />}
          </div>
        )
      },
      afterFile: () => {
        const there = placement.onFile.get(file.name)
        return there && there.length > 0 ? <>{there.map(entry => card(entry.index))}</> : null
      },
    }
    // The page's store and sender do not change while it is drawn.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [placement, asking, held, split, found, open, done, status])
  return <Patch patch={file.diff} extras={extras} />
}

/** A file with no lines to show (a binary file, or one too large for GitHub to send): its name, and why. */
function BareFile({ name, status }: { name: string; status: string }) {
  const { colors, scale } = useLook()
  const slash = name.lastIndexOf('/')
  const folder = slash >= 0 ? name.slice(0, slash + 1) : ''
  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: '100%', flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, width: '100%', height: 36 * scale, paddingLeft: 12, paddingRight: 12, backgroundColor: colors.surface2 }}>
        <Icon name="file" color={colors.inkSubtle} />
        <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
          {folder && <text style={{ color: colors.inkSubtle, fontFamily: 'Consolas', fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{folder}</text>}
          <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 * scale, fontWeight: 600, whiteSpace: 'nowrap', flexShrink: 0 }}>{name.slice(slash + 1)}</text>
        </div>
        <Text size="xs" tone="subtle">{status}</Text>
      </div>
      <div style={{ display: 'flex', paddingLeft: 16, paddingTop: 8 }}><Text size="xs" tone="subtle">A binary file, or too large for GitHub to show.</Text></div>
    </div>
  )
}

export function Files({ detail, state, store, split, onSplit, onSend }: Shared & { split: boolean; onSplit: () => void; onSend: (message: Message) => void }) {
  const { files } = detail
  const rows = files.rows.filter(file => matchesFilter(file.name, state.filter))
  return (
    <>
      {files.problem && <div style={{ display: 'flex', width: '100%', paddingLeft: 16, paddingRight: 16, paddingBottom: 12 }}><Text tone="danger">{files.problem}</Text></div>}
      {rows.length === 0 && !files.problem && <div style={{ display: 'flex', width: '100%', paddingLeft: 16, paddingRight: 16, paddingBottom: 12 }}><Text tone="subtle">{state.filter ? 'No file matches.' : 'No files changed.'}</Text></div>}
      {rows.map(file => {
        const open = state.open[file.name] ?? startsOpen(file, files.rows.length)
        const done = !!file.diff && state.viewed[file.name] === fingerprint(file.diff)
        return (
          <div key={file.name} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingBottom: 16 }}>
            {file.diff
              ? <FileDiff file={{ name: file.name, diff: file.diff }} status={file.status} open={open} done={done} state={state} store={store} split={split} onSplit={onSplit} onSend={onSend} />
              : <BareFile name={file.name} status={file.status} />}
          </div>
        )
      })}
    </>
  )
}

export function Checks({ detail, onFix, onOpen }: { detail: PullDetail; onFix?: (check: PullDetail['checks']['rows'][number]) => void; onOpen?: (url: string) => void }) {
  const { colors, scale } = useLook()
  const { checks } = detail
  return (
    <>
      {checks.problem && <Text tone="danger">{checks.problem}</Text>}
      {checks.rows.length === 0 && !checks.problem && <Text tone="subtle">No checks ran on the newest commit.</Text>}
      {checks.rows.map(check => {
        const failed = ['failure', 'timed_out', 'cancelled'].includes(check.conclusion)
        const passed = check.conclusion === 'success'
        return (
          <div key={check.id} testId={`check-${check.id}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, minHeight: 30 }}>
            <Icon name={passed ? 'ok' : failed ? 'failed' : 'info'} color={passed ? colors.success : failed ? colors.danger : colors.inkSubtle} size={15} />
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text oneLine>{check.name}</Text>
            </div>
            {passed ? <text style={{ color: colors.success, fontSize: TYPE.label * scale }}>success</text> : <Text size="xs" tone={failed ? 'danger' : 'muted'}>{check.conclusion || check.status}</Text>}
            <Text size="xs" tone="subtle">{check.took}</Text>
            {failed && onFix && <PressButton testId={`check-fix-${check.id}`} label={`Fix the failed check ${check.name} with Vivianne`} onPress={() => onFix(check)}>Fix with Vivianne</PressButton>}
            {onOpen && safeLink(check.url) && <IconButton testId={`check-open-${check.id}`} icon="link" label={`Open ${check.name} on GitHub`} box={24} glyph={14} onPress={() => onOpen(check.url)} />}
          </div>
        )
      })}
    </>
  )
}
