// The picked pull request: what it is, what can be done to it, and its tabs.
import type { PullDetail } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { ReviewTab } from './ReviewTab'
import type { ReviewsState, ReviewsStore, Tab } from './store'
import { Checks, Conversation, Files } from './Tabs'
import { fill } from '../../ui/layout'

export function PullView({ detail, state, store }: { detail: PullDetail; state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const { pull, files, checks } = detail
  const open = pull.state === 'open' || pull.state === 'draft'
  const tabs: [Tab, string][] = [
    ['talk', 'Conversation'],
    ['files', `Files changed ${files.rows.length}`],
    ['checks', `Checks ${checks.rows.length}`],
    ['review', 'Review'],
  ]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8, padding: 16, paddingBottom: 8, borderBottomWidth: 1, borderColor: colors.hairline }}>
        <Text size="lg" weight={600}>{`${pull.title} #${pull.number}`}</Text>
        <Text size="xs" tone="subtle">{`${pull.state} · ${pull.author} · ${pull.head} into ${pull.base} · +${pull.added} -${pull.removed}`}</Text>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          <PressButton testId="checkout" onPress={() => store.checkOut(pull.head)}>Check out</PressButton>
          {open && <PressButton testId="merge" onPress={() => store.openMerge(false)}>Squash and merge…</PressButton>}
          {open && <PressButton testId="auto-merge" onPress={() => store.openMerge(true)}>Auto-merge…</PressButton>}
          {open && <PressButton testId="close-pull" kind="danger" onPress={() => store.setOpen(false)}>Close</PressButton>}
          {pull.state === 'closed' && <PressButton testId="reopen-pull" onPress={() => store.setOpen(true)}>Reopen</PressButton>}
          {state.busy && <Text size="xs" tone="subtle">{`${state.busy}…`}</Text>}
        </div>
        {state.said && <Text testId="said" tone="muted">{state.said}</Text>}
        {state.problem && <Text testId="problem" tone="danger">{state.problem}</Text>}
        <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
          {tabs.map(([tab, label]) => (
            <PressButton key={tab} testId={`tab-${tab}`} kind="quiet" selected={state.tab === tab} onPress={() => store.show(tab)}>{label}</PressButton>
          ))}
        </div>
      </div>
      {state.tab === 'files' ? (
        // A pull request can change thousands of files: only the ones in sight are laid out.
        <virtual-list key={`${pull.number}-files`} estimatedItemHeight={40} style={{ ...fill, scrollbarColor: colors.hairlineStrong }}>
          <Files detail={detail} state={state} store={store} />
        </virtual-list>
      ) : (
      <div key={`${pull.number}-${state.tab}`} style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', gap: 10, padding: 16 }}>
          {state.tab === 'talk' && <Conversation detail={detail} state={state} store={store} />}
          {state.tab === 'checks' && <Checks detail={detail} />}
          {state.tab === 'review' && <ReviewTab state={state} store={store} />}
        </div>
      </div>
      )}
    </div>
  )
}
