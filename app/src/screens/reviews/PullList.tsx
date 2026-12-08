// The pull requests, open or closed: a heading, the two lists to switch between, a search, and a row to a request.
import { Button } from '@gpuix/react'
import type { PullRow, PullState } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Field } from '../../ui/field'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const ago = (pull: PullRow) => pull.updated.replace(/ ago$/, '')

/** What a row's glyph says of the request, in the theme's colours. */
function useTone() {
  const { colors } = useLook()
  return (state: PullState) => (state === 'open' ? colors.success : state === 'merged' ? colors.accentText : state === 'closed' ? colors.danger : colors.inkSubtle)
}

/** The two lists, side by side in a recessed track; the one shown is raised, and carries its count. */
function Segments({ state, store }: { state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const count = state.list && 'value' in state.list ? state.list.value.rows.length : null
  const one = (testId: string, label: string, on: boolean, pick: () => void) => (
    <Button
      testId={testId}
      aria-label={label}
      aria-selected={on}
      onClick={pick}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'center', flexGrow: 1, gap: 8, height: 32, borderRadius: radius.control, cursor: 'pointer', backgroundColor: on ? colors.surface3 : 'transparent', hover: { backgroundColor: on ? colors.surface3 : `${colors.surface2}80` }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <text style={{ color: on ? colors.ink : colors.inkMuted, fontSize: 13, fontWeight: on ? 600 : 400 }}>{label}</text>
      {on && count !== null && (
        <div style={{ display: 'flex', paddingLeft: 6, paddingRight: 6, borderRadius: 8, backgroundColor: colors.surface2 }}>
          <text style={{ color: colors.inkMuted, fontSize: 11 }}>{String(count)}</text>
        </div>
      )}
    </Button>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, gap: 2, padding: 3, borderRadius: radius.control + 2, backgroundColor: colors.recess }}>
      {one('show-open', 'Open', !state.closed, () => store.showClosed(false))}
      {one('show-closed', 'Closed', state.closed, () => store.showClosed(true))}
    </div>
  )
}

export function PullList({ state, store }: { state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const tone = useTone()
  const wanted = state.search.trim().toLowerCase()
  const seen = (pull: PullRow) => !wanted || `${pull.title} #${pull.number} ${pull.branch} ${pull.author}`.toLowerCase().includes(wanted)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, paddingLeft: 16, paddingRight: 12, paddingTop: 14, paddingBottom: 10 }}>
        <Text size="lg" weight={600}>Pull requests</Text>
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <IconButton testId="refresh" icon="replace" label="Refresh" onPress={() => void store.readList()} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10, paddingLeft: 12, paddingRight: 12, paddingBottom: 10 }}>
        <Segments state={state} store={store} />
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
                        <Text size="xs" tone="subtle" oneLine>{`#${pull.number} · ${pull.branch} · ${pull.state}`}</Text>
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
