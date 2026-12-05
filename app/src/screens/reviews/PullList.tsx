// The pull requests, open or closed.
import { PressButton, Row } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'
import { fill } from '../../ui/layout'

export function PullList({ state, store }: { state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: 340, flexShrink: 0, minHeight: 0, borderRightWidth: 1, borderColor: colors.hairline }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 4, padding: 8 }}>
        <PressButton testId="show-open" kind="quiet" selected={!state.closed} onPress={() => store.showClosed(false)}>Open</PressButton>
        <PressButton testId="show-closed" kind="quiet" selected={state.closed} onPress={() => store.showClosed(true)}>Closed</PressButton>
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <PressButton testId="refresh" kind="quiet" onPress={() => void store.readList()}>Refresh</PressButton>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 1, paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}>
          <Loaded read={state.list}>
            {list => (
              <>
                {list.rows.length === 0 && <Text tone="subtle">{`No ${state.closed ? 'closed' : 'open'} pull requests.`}</Text>}
                {list.rows.map(pull => (
                  <Row key={pull.number} testId={`pull-${pull.number}`} label={`#${pull.number} ${pull.title}, ${pull.state}`} selected={state.picked === pull.number} onPress={() => store.pick(pull.number)}>
                    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 5, paddingBottom: 5, gap: 2 }}>
                      <Text weight={500} oneLine>{pull.title}</Text>
                      <Text size="xs" tone="subtle" oneLine>{`#${pull.number} · ${pull.state} · ${pull.author} · ${pull.updated}`}</Text>
                    </div>
                  </Row>
                ))}
                {list.capped && <Text size="xs" tone="subtle">There are more than are listed here.</Text>}
              </>
            )}
          </Loaded>
        </div>
      </div>
    </div>
  )
}
