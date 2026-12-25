// The pull requests, open or closed: a heading, the two lists to switch between, a search, and a row to a request. A
// row is two lines: the title and its age, then what stands (checks, review, size) and where it is. The list is told
// apart from the rest of the page by the one hairline the page has, on its edge, and by nothing else.
import type { PullRow, PullState } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { PaneHead } from '../../ui/panes'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { groupPulls, sizeWords, standingWords } from './needs'
import { Inset, Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const ago = (pull: PullRow) => pull.updated.replace(/ ago$/, '')

/** What a row's glyph says of the request, in the theme's colours. The state is also in the row's words. */
function useTone() {
  const { colors } = useLook()
  return (state: PullState) => (state === 'open' ? colors.success : state === 'merged' ? colors.accentText : state === 'closed' ? colors.danger : colors.inkSubtle)
}

export function PullList({ state, store, focusSearch }: { state: ReviewsState; store: ReviewsStore; focusSearch?: { current: (() => void) | null } }) {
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
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8, paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}>
        <div style={{ display: 'flex', marginLeft: -2 }}><Choice testId="show" value={state.closed ? 'closed' : 'open'} onPick={id => store.showClosed(id === 'closed')} options={[{ id: 'open', label: counted('Open', !state.closed) }, { id: 'closed', label: counted('Closed', state.closed) }]} /></div>
        <Field testId="pull-search" label="Search pull requests" placeholder="Search pull requests  ( / )" value={state.search} onChange={store.find} focus={focusSearch} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}>
          {state.listProblem && <Inset><Text testId="list-problem" tone="danger">{`${state.listProblem} Showing what was read before.`}</Text></Inset>}
          <Loaded inset read={state.list}>
            {list => {
              const rows = list.rows.filter(seen)
              return (
                <>
                  {rows.length === 0 && <Inset><Text tone="subtle">{wanted ? 'Nothing matches.' : `No ${state.closed ? 'closed' : 'open'} pull requests.`}</Text></Inset>}
                  {(state.closed ? [{ need: 'all' as const, title: '', rows }] : groupPulls(rows)).map(group => (
                    <div key={group.need} testId={`need-${group.need}`} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                      {group.title && <div style={{ display: 'flex', paddingLeft: 8, paddingTop: 12, paddingBottom: 4 }}><Text size="xs" weight={600} tone="muted">{`${group.title} (${group.rows.length})`}</Text></div>}
                      {group.rows.map(pull => {
                        const words = standingWords(pull)
                        const size = sizeWords(pull)
                        const bad = pull.extra?.checks === 'failing' || pull.extra?.mergeable === 'no' || pull.extra?.decision === 'changes'
                        // What stands comes first, so a narrow list cuts the branch and not the news.
                        const meta = [`#${pull.number}`, pull.state === 'open' ? '' : pull.state, ...words, size, pull.branch].filter(Boolean).join(' · ')
                        return (
                          <Row key={pull.number} testId={`pull-${pull.number}`} label={`#${pull.number} ${pull.title}, ${pull.state}${words.length ? `, ${words.join(', ')}` : ''}`} selected={state.picked === pull.number} onPress={() => store.pick(pull.number)}>
                            <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 2 }}>
                              <Icon name="reviews" color={tone(pull.state)} size={16} />
                            </div>
                            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 5, paddingBottom: 5 }}>
                              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minWidth: 0 }}>
                                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}><Text weight={600} oneLine>{pull.title}</Text></div>
                                <Text size="xs" tone="subtle">{ago(pull)}</Text>
                              </div>
                              <Text size="xs" tone={bad ? 'danger' : 'muted'} oneLine>{meta}</Text>
                            </div>
                          </Row>
                        )
                      })}
                    </div>
                  ))}
                  {list.capped && <Inset><Text size="xs" tone="subtle">There are more than are listed here.</Text></Inset>}
                </>
              )
            }}
          </Loaded>
        </div>
      </div>
    </div>
  )
}
