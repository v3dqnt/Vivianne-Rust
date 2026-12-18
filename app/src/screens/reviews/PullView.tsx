// The picked pull request: a bar of tabs and actions, then its title, a table of facts, its description and what has
// been said and checked. Files changed is the other tab.
import type { ReactNode } from 'react'
import type { PullDetail } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { useConfirm } from '../../ui/controls'
import { measure, TYPE } from '../../ui/typeset'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { fill } from '../../ui/layout'
import { Reply } from '../chat/Reply'
import { ReviewTab } from './ReviewTab'
import { StateBadge } from './parts'
import type { ReviewsState, ReviewsStore } from './store'
import { Checks, Conversation, Files } from './Tabs'

/** One fact of the table: a glyph and its name on the left, its value to the right of a fixed column. */
function Prop({ icon, name, children }: { icon: IconName; name: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 12, minHeight: 32 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, width: 116 }}>
        <Icon name={icon} color={colors.inkSubtle} size={15} />
        <Text tone="muted">{name}</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 8 }}>{children}</div>
    </div>
  )
}

/** A section's name over a hairline, as the description's is. */
function Heading({ children }: { children: string }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10, paddingTop: 14 }}>
      <Text size="lg" weight={600}>{children}</Text>
      <div style={{ display: 'flex', width: '100%', height: 1, backgroundColor: colors.hairline }} />
    </div>
  )
}

function Summary({ detail, state, store }: { detail: PullDetail; state: ReviewsState; store: ReviewsStore }) {
  const { colors, scale } = useLook()
  const { pull, checks, reviews } = detail
  const failed = checks.rows.filter(check => ['failure', 'timed_out', 'cancelled'].includes(check.conclusion)).length
  const passed = checks.rows.filter(check => check.conclusion === 'success').length
  const comments = reviews.rows.length
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: measure(TYPE.body) + 120, gap: 12, padding: 24, paddingTop: 20 }}>
      <text style={{ width: '100%', color: colors.ink, fontSize: 24 * scale, lineHeight: 30 * scale, fontWeight: 500 }}>{pull.title}</text>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 24, height: 24, borderRadius: 12, backgroundColor: colors.surface3 }}>
          <text style={{ color: colors.ink, fontSize: TYPE.label * scale, fontWeight: 500 }}>{pull.author.slice(0, 1).toUpperCase()}</text>
        </div>
        <Text weight={600}>{pull.author}</Text>
        <Text tone="subtle">{`· ${pull.opened}`}</Text>
        <StateBadge state={pull.state} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, paddingTop: 8, paddingBottom: 8 }}>
        <Prop icon="git" name="Branch">
          <Text weight={600}>{pull.head}</Text>
          <Icon name="chevronRight" color={colors.inkSubtle} size={12} />
          <Text weight={600}>{pull.base}</Text>
          <text style={{ color: colors.success, fontSize: 13 * scale }}>{`+${pull.added}`}</text>
          <text style={{ color: colors.danger, fontSize: 13 * scale }}>{`-${pull.removed}`}</text>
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

      <Heading>Description</Heading>
      {pull.body.trim() ? <Reply source={pull.body} /> : <Text tone="subtle">No description.</Text>}

      <Heading>Conversation</Heading>
      <Conversation detail={detail} state={state} store={store} />

      <Heading>Checks</Heading>
      <Checks detail={detail} />

      <Heading>Review</Heading>
      <ReviewTab state={state} store={store} />
    </div>
  )
}

export function PullView({ detail, state, store }: { detail: PullDetail; state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const { pull, files } = detail
  const open = pull.state === 'open' || pull.state === 'draft'
  const confirm = useConfirm()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      {/* Two groups that wrap as a whole: on a narrow pane the actions go under the tabs instead of past the edge. */}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', flexShrink: 0, gap: 6, padding: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 6 }}>
        <PressButton testId="tab-talk" kind="quiet" selected={state.tab === 'talk'} onPress={() => store.show('talk')}>Summary</PressButton>
        <PressButton testId="tab-files" kind="quiet" selected={state.tab === 'files'} onPress={() => store.show('files')} label="Files changed">{`Files ${files.rows.length}`}</PressButton>
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexShrink: 1, minWidth: 0, gap: 6 }}>
        <IconButton testId="reread" icon="refresh" label="Read it again" onPress={() => store.pick(pull.number)} />
        <PressButton testId="checkout" onPress={() => store.checkOut(pull.head)}>Check out</PressButton>
        {open && <PressButton testId="auto-merge" onPress={() => store.openMerge(true)}>Auto-merge…</PressButton>}
        {open && <PressButton testId="merge" kind="primary" onPress={() => store.openMerge(false)}>Squash and merge…</PressButton>}
        {open && <PressButton testId="close-pull" kind="danger" onPress={() => confirm.ask({ title: `Close #${pull.number}?`, detail: 'It is closed on GitHub without merging. You can reopen it.', yes: 'Close pull request', go: () => store.setOpen(false) })}>Close</PressButton>}
        {pull.state === 'closed' && <PressButton testId="reopen-pull" onPress={() => store.setOpen(true)}>Reopen</PressButton>}
        </div>
      </div>
      <div style={{ display: 'flex', flexShrink: 0, width: '100%', height: 1, backgroundColor: colors.hairline }} />
      {(state.busy || state.said || state.problem) && (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingLeft: 16, paddingRight: 16, paddingTop: 8 }}>
          {state.busy && <Text size="xs" tone="subtle">{`${state.busy}…`}</Text>}
          {state.said && <Text testId="said" tone="muted">{state.said}</Text>}
          {state.problem && <Text testId="problem" tone="danger">{state.problem}</Text>}
        </div>
      )}
      {state.tab === 'files' ? (
        // A pull request can change thousands of files: only the ones in sight are laid out.
        <virtual-list key={`${pull.number}-files`} estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <Files detail={detail} state={state} store={store} />
        </virtual-list>
      ) : (
        <div key={`${pull.number}-talk`} style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
          <Summary detail={detail} state={state} store={store} />
        </div>
      )}
      {confirm.box}
    </div>
  )
}
