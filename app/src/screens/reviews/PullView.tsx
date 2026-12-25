// The picked pull request: a bar of two tabs and a menu, the one line that says whether it can merge (and its one
// button), then the title, a table of facts, the description and what has been said and checked. Files changed is the
// other tab. Everything starts 16 in, as the list's words do; sections are told apart by space and a small label, not
// by lines or boxes.
import type { ReactNode } from 'react'
import { useMemo } from 'react'
import { openAddress, type Message, type PullDetail } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { Choice, useConfirm } from '../../ui/controls'
import { DiffBar } from '../../ui/DiffBar'
import { countViewed, fingerprint, matchesFilter, viewedWords } from '../../ui/diffFiles'
import { measure, TYPE } from '../../ui/typeset'
import { Icon, type IconName } from '../../ui/icon'
import { safeLink } from '../../ui/links'
import { Menu, type MenuEntry } from '../../ui/menu'
import { Clipped, Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { fill } from '../../ui/layout'
import { Reply } from '../chat/Reply'
import { canMerge } from './merge'
import { MergeLine } from './MergeLine'
import { ReviewTab } from './ReviewTab'
import { StateBadge } from './parts'
import type { ReviewsState, ReviewsStore } from './store'
import { Checks, Conversation, Files } from './Tabs'
import { Walkthrough } from './Walkthrough'

/** One fact of the table: a glyph and its name on the left, its value to the right of a fixed column. */
function Prop({ icon, name, children }: { icon: IconName; name: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 12, minHeight: 30 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, width: 112 }}>
        <Icon name={icon} color={colors.inkSubtle} size={15} />
        <Text tone="muted">{name}</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 8 }}>{children}</div>
    </div>
  )
}

/** A section's name: the design's small label, with space above it. Not ruled off, and nothing is boxed under it. */
function Heading({ children }: { children: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, paddingTop: 20 }}>
      <Text size="xs" weight={600} tone="subtle">{children}</Text>
    </div>
  )
}

function Summary({ detail, state, store, onSend, onOpenIssue }: { detail: PullDetail; state: ReviewsState; store: ReviewsStore; onSend: (message: Message) => void; onOpenIssue?: (number: number) => void }) {
  const { colors, scale } = useLook()
  const { pull, checks, reviews } = detail
  const failed = checks.rows.filter(check => ['failure', 'timed_out', 'cancelled'].includes(check.conclusion)).length
  const passed = checks.rows.filter(check => check.conclusion === 'success').length
  const comments = reviews.rows.length
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: measure(TYPE.body) + 120, gap: 12, paddingLeft: 16, paddingRight: 24, paddingTop: 8, paddingBottom: 40 }}>
      <Text size="lg" weight={600}>{pull.title}</Text>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 24, height: 24, borderRadius: 12, backgroundColor: colors.surface3 }}>
          <text style={{ color: colors.ink, fontSize: TYPE.label * scale, fontWeight: 500 }}>{pull.author.slice(0, 1).toUpperCase()}</text>
        </div>
        <Text weight={600}>{pull.author}</Text>
        <Text tone="subtle">{`· ${pull.opened}`}</Text>
        <StateBadge state={pull.state} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, paddingTop: 4 }}>
        <Prop icon="git" name="Branch">
          <Clipped weight={600}>{pull.head}</Clipped>
          <Icon name="chevronRight" color={colors.inkSubtle} size={12} />
          <Clipped weight={600}>{pull.base}</Clipped>
          <text style={{ color: colors.success, fontSize: 13 * scale }}>{`+${pull.added}`}</text>
          <text style={{ color: colors.danger, fontSize: 13 * scale }}>{`−${pull.removed}`}</text>
        </Prop>
        <Prop icon="changes" name="Commits"><Text tone="muted">{pull.commits === 1 ? '1 commit' : `${pull.commits} commits`}</Text></Prop>
        <Prop icon="chatBubble" name="Comments"><Text tone="muted">{comments === 0 ? 'No comments' : comments === 1 ? '1 comment' : `${comments} comments`}</Text></Prop>
        <Prop icon="ok" name="Checks">
          {checks.rows.length === 0 ? <Text tone="muted">None ran</Text> : (
            <>
              {passed > 0 && <text style={{ color: colors.success, fontSize: TYPE.small * scale }}>{`${passed} successful`}</text>}
              {failed > 0 && <Text tone="danger">{`${failed} failed`}</Text>}
            </>
          )}
        </Prop>
      </div>

      <Heading>Walkthrough</Heading>
      <Walkthrough detail={detail} state={state} store={store} guides={!!state.pane && 'value' in state.pane && state.pane.value.guides} onOpenIssue={onOpenIssue} onArea={name => { store.findFile(name); store.show('files') }} />

      <Heading>Description</Heading>
      {pull.body.trim() ? <Reply source={pull.body} /> : <Text tone="subtle">No description.</Text>}

      <Heading>Conversation</Heading>
      <Conversation detail={detail} state={state} store={store} onSend={onSend} />

      <Heading>Checks</Heading>
      <Checks detail={detail} onFix={check => void store.checkMessage(check).then(message => message && onSend(message))} onOpen={url => { const link = safeLink(url); if (link) openAddress(link) }} />

      <Heading>Review</Heading>
      <ReviewTab state={state} store={store} detail={{ files: detail.files.rows }} onSend={onSend} />
    </div>
  )
}

export function PullView({ detail, state, store, onSend, onOpenIssue, split, onSplit, focusFilter }: {
  detail: PullDetail
  state: ReviewsState
  store: ReviewsStore
  /** Puts a message in front of the person, to send to Vivianne. */
  onSend: (message: Message) => void
  onOpenIssue?: (number: number) => void
  split: boolean
  onSplit: () => void
  focusFilter: { current: (() => void) | null }
}) {
  const { colors } = useLook()
  const { pull, files } = detail
  const open = pull.state === 'open' || pull.state === 'draft'
  const confirm = useConfirm()
  const pane = state.pane && 'value' in state.pane ? state.pane.value : null
  const said = canMerge({ detail, found: pane?.found, dismissed: state.dismissed, reviewerChosen: !!pane?.reviewerChosen, reviewing: !!pane?.running })
  const names = useMemo(() => files.rows.filter(file => matchesFilter(file.name, state.filter)).map(file => file.name), [files.rows, state.filter])
  const prints = useMemo(() => Object.fromEntries(files.rows.filter(file => file.diff).map(file => [file.name, fingerprint(file.diff ?? '')])), [files.rows])
  const next = () => {
    const step = said.next
    if (step.id === 'conflicts') return store.checkOut(pull.head)
    if (step.id === 'checks') {
      const failed = store.firstFailedCheck()
      return void (failed && store.checkMessage(failed).then(message => message && onSend(message)))
    }
    if (step.id === 'changes') {
      const asked = [...detail.reviews.rows].reverse().find(row => row.when.startsWith('requested changes') && row.text.trim())
      return void (asked && store.saidMessage(asked.who, asked.text).then(message => message && onSend(message)))
    }
    if (step.id === 'findings') return void store.fixMessage('all').then(message => message && onSend(message))
    if (step.id === 'review') return store.startReview()
    if (step.id === 'merge') return store.openMerge(false)
  }
  const held = state.pending.comments.length
  const link = safeLink(pull.url)
  // The one next step is the line below the bar. What else can be done to the request is here, behind one button.
  const more: MenuEntry[] = [
    ...(link ? [{ id: 'open-pull', label: 'Open on GitHub', onPress: () => openAddress(link) }] : []),
    { id: 'checkout', label: 'Check out the branch', onPress: () => store.checkOut(pull.head) },
    ...(open && held === 0 ? [{ id: 'review-submit', label: 'Write a review…', onPress: store.openSubmit }] : []),
    ...(open ? [{ id: 'auto-merge', label: 'Auto-merge…', onPress: () => store.openMerge(true) }, { id: 'merge', label: 'Squash and merge…', onPress: () => store.openMerge(false) }] : []),
    ...(open || pull.state === 'closed' ? ['separator' as const] : []),
    ...(open ? [{ id: 'close-pull', label: 'Close pull request…', onPress: () => confirm.ask({ title: `Close #${pull.number}?`, detail: 'It is closed on GitHub without merging. You can reopen it.', yes: 'Close pull request', go: () => store.setOpen(false) }) }] : []),
    ...(pull.state === 'closed' ? [{ id: 'reopen-pull', label: 'Reopen', onPress: () => store.setOpen(true) }] : []),
  ]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      {/* Two groups that wrap as a whole: on a narrow pane the actions go under the tabs instead of past the edge. */}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', flexShrink: 0, gap: 6, paddingLeft: 6, paddingRight: 12, paddingBottom: 8 }}>
        <Choice testId="tab" value={state.tab} onPick={store.show} options={[{ id: 'talk', label: 'Summary' }, { id: 'files', label: `Files ${files.rows.length}` }]} />
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 4 }}>
          {open && held > 0 && <PressButton testId="review-submit" onPress={store.openSubmit}>{`Submit review (${held})…`}</PressButton>}
          <IconButton testId="reread" icon="refresh" label="Read it again" onPress={() => store.pick(pull.number)} />
          <Menu align="end" entries={more} trigger={(press, shown) => <IconButton testId="more" icon="more" label="More on this pull request" selected={shown} onPress={press} />} />
        </div>
      </div>
      {open && <MergeLine said={said} onNext={next} />}
      {state.tab === 'files' && (
        <div style={{ display: 'flex', flexShrink: 0, paddingTop: 10 }}>
          <DiffBar
            filter={state.filter}
            onFilter={store.findFile}
            focus={focusFilter}
            viewed={viewedWords(countViewed(state.viewed, prints), Object.keys(prints).length)}
            position={state.current && names.includes(state.current) ? `${names.indexOf(state.current) + 1} of ${names.length}` : `${names.length} of ${files.rows.length} files`}
            onPrevious={() => store.step(names, -1)}
            onNext={() => store.step(names, 1)}
            split={split}
            onSplit={onSplit}
          />
        </div>
      )}
      {(state.busy || state.said || state.problem) && (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingLeft: 16, paddingRight: 16, paddingBottom: 8 }}>
          {state.busy && <Text size="xs" tone="subtle">{`${state.busy}…`}</Text>}
          {state.said && <Text testId="said" tone="muted">{state.said}</Text>}
          {state.problem && <Text testId="problem" tone="danger">{state.problem}</Text>}
        </div>
      )}
      {state.tab === 'files' ? (
        // A pull request can change thousands of files: only the ones in sight are laid out.
        <virtual-list key={`${pull.number}-files`} estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <Files detail={detail} state={state} store={store} split={split} onSplit={onSplit} onSend={onSend} />
        </virtual-list>
      ) : (
        <div key={`${pull.number}-talk`} style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
          <Summary detail={detail} state={state} store={store} onSend={onSend} onOpenIssue={onOpenIssue} />
        </div>
      )}
      {confirm.box}
    </div>
  )
}
