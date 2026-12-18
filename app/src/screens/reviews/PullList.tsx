// The pull requests, open or closed: a heading, the two lists to switch between, a search, and a row to a request.
import type { PullRow, PullState } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { PaneHead } from '../../ui/panes'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const ago = (pull: PullRow) => pull.updated.replace(/ ago$/, '')

/** What a row's glyph says of the request, in the theme's colours. */
function useTone() {
  const { colors } = useLook()
  return (state: PullState) => (state === 'open' ? colors.success : state === 'merged' ? colors.accentText : state === 'closed' ? colors.danger : colors.inkSubtle)
}

export function PullList({ state, store }: { state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const tone = useTone()
  const wanted = state.search.trim().toLowerCase()
  const count = state.list && 'value' in state.list ? state.list.value.rows.length : null
  /** The list on show says how many it has. */
  const counted = (label: string, on: boolean) => (on && count !== null ? `${label} ${count}` : label)
  const seen = (pull: PullRow) => !wanted || `${pull.title} #${pull.number} ${pull.branch} ${pull.author}`.toLowerCase().includes(wanted)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <PaneHead title="Pull requests" about="What is waiting on a review, and what was settled." end={<IconButton testId="refresh" icon="refresh" label="Refresh" onPress={() => void store.readList()} />} />
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10, paddingLeft: 12, paddingRight: 12, paddingBottom: 10 }}>
        <Choice testId="show" value={state.closed ? 'closed' : 'open'} onPick={id => store.showClosed(id === 'closed')} options={[{ id: 'open', label: counted('Open', !state.closed) }, { id: 'closed', label: counted('Closed', state.closed) }]} />
        <Field testId="pull-search" label="Search pull requests" placeholder="Search pull requests" value={state.search} onChange={store.find} />
      </div>
      <div style={{ display: 'flex', flexShrink: 0, width: '100%', height: 1, backgroundColor: colors.hairline }} />
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, padding: 8 }}>
          <Loaded read={state.list}>
            {list => {
              const rows = list.rows.filter(seen)
              return (
                <>
                  {rows.length === 0 && <Text tone="subtle">{wanted ? 'Nothing matches.' : `No ${state.closed ? 'closed' : 'open'} pull requests.`}</Text>}
                  {rows.map(pull => (
                    <Row key={pull.number} testId={`pull-${pull.number}`} label={`#${pull.number} ${pull.title}, ${pull.state}`} selected={state.picked === pull.number} onPress={() => store.pick(pull.number)}>
                      <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 4 }}>
                        <Icon name="reviews" color={tone(pull.state)} size={16} />
                      </div>
                      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 8, paddingBottom: 8, gap: 3 }}>
                        <Text weight={600} oneLine>{pull.title}</Text>
                        <Text size="xs" tone="subtle" oneLine>{[`#${pull.number}`, pull.branch, pull.state === 'open' ? '' : pull.state].filter(Boolean).join(' · ')}</Text>
                      </div>
                      <Text size="xs" tone="subtle">{ago(pull)}</Text>
                    </Row>
                  ))}
                  {list.capped && <Text size="xs" tone="subtle">There are more than are listed here.</Text>}
                </>
              )
            }}
          </Loaded>
        </div>
      </div>
    </div>
  )
}
