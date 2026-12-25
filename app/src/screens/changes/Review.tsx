// Review before a commit: the answer to "ready to commit?" (what to look at; it warns and never blocks), and the
// reviewer's findings grouped by severity. A finding is drawn in full once, under its line on the diff; the list holds
// one line for each, to tick it, to go to it and to fix or dismiss it.
import type { ReactNode } from 'react'
import type { Message } from '../../bridge'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Checkbox } from '../../ui/controls'
import { findingId, Severity, type Shown } from '../../ui/findings'
import { Icon } from '../../ui/icon'
import { SEVERITIES } from '../../ui/findingPlace'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { heads, lines, outOfDate, standing } from './ready'
import { Item } from './parts'
import type { ChangesState, ChangesStore } from './store'

/** Whether the file of a view's `work` has been viewed as it is now. */
export const isViewedNow = (state: ChangesState, path: string) => !!state.inspect && state.viewed[path] === state.inspect.marks[path]

/** What to look at before committing. Empty, it says nothing at all until a review has run. The mark in front of the
 * question is the answer in short (a warning, a note, or a tick), and each line has its own mark, so colour is never alone. */
export function Ready({ state }: { state: ChangesState }) {
  const { colors } = useLook()
  const work = state.view?.work ?? []
  if (work.length === 0) return null
  const pane = state.pane
  const h = heads({ work, found: pane?.found ?? null, dismissed: state.dismissed, outOfDate: outOfDate(pane, state.inspect), viewed: path => isViewedNow(state, path), inspect: state.inspect })
  const said = lines(h, !!pane?.found)
  const warned = said.some(line => line.warn)
  return (
    <div testId="ready" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Icon name={warned ? 'warning' : said.length > 0 ? 'info' : 'ok'} color={warned ? colors.danger : said.length > 0 ? colors.inkSubtle : colors.success} size={16} />
        <Text weight={600}>Ready to commit?</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 24 }}>
        {said.length === 0 && <Text size="xs" tone="muted">{pane?.found ? 'Nothing stands in the way.' : 'Nothing to warn of yet. A review can look closer.'}</Text>}
        {said.map(line => (
          <div key={line.id} testId={`ready-${line.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Icon name={line.warn ? 'warning' : 'info'} color={line.warn ? colors.danger : colors.inkSubtle} size={13} />
              <Text size="xs" tone={line.warn ? 'danger' : 'muted'}>{line.text}</Text>
            </div>
            {line.where.slice(0, 5).map(place => <div key={place} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, paddingLeft: 19 }}><Clipped size="xs" tone="subtle" mono>{place}</Clipped></div>)}
            {line.where.length > 5 && <div style={{ display: 'flex', paddingLeft: 19 }}><Text size="xs" tone="subtle">{`and ${line.where.length - 5} more`}</Text></div>}
          </div>
        ))}
        <Text size="xs" tone="subtle">This only warns. You can still commit.</Text>
      </div>
    </div>
  )
}

/** One finding as a line of the list: a tick, what it is and where, and its moves as icons. With a file to go to the line
 * is pressed to show it; without one (a finding about no changed file) it is only words. */
function FindingLine({ id, finding, old, ticked, onTick, onShow, onFix, onDismiss }: {
  id: string
  finding: Shown
  old: boolean
  ticked: boolean
  onTick: () => void
  onShow?: () => void
  onFix: () => void
  onDismiss: () => void
}) {
  const { colors } = useLook()
  const words = (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 4, paddingBottom: 4 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minWidth: 0 }}>
        <Severity severity={finding.severity} />
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}><Text size="xs" tone="subtle" mono oneLine>{finding.location}</Text></div>
        {old && <Text size="xs" tone="muted">Out of date</Text>}
      </div>
      {onShow ? <Text tone="muted" oneLine>{finding.text}</Text> : <Text tone="muted">{finding.text}</Text>}
    </div>
  )
  const tick = <Checkbox testId={`finding-tick-${id}`} on={ticked} label={`${ticked ? 'Leave out' : 'Add'} the ${finding.severity} finding at ${finding.location} ${ticked ? 'from' : 'to'} the ones to fix`} onChange={onTick} />
  const moves = (
    <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0 }}>
      <IconButton testId={`finding-fix-${id}`} icon="bot" label={`Fix the ${finding.severity} finding at ${finding.location} with Vivianne`} box={24} glyph={14} onPress={onFix} />
      <IconButton testId={`finding-dismiss-${id}`} icon="close" label={`Dismiss the finding at ${finding.location}`} box={24} glyph={14} onPress={onDismiss} />
    </div>
  )
  if (onShow) {
    return (
      <Row testId={`finding-${id}`} label={`${finding.severity} finding at ${finding.location}: ${finding.text}. Show it in the diff.`} onPress={onShow} start={tick} end={moves}>
        {words}
      </Row>
    )
  }
  return (
    <div testId={`finding-${id}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', flexShrink: 0, paddingRight: 2, borderRadius: radius.row, backgroundColor: 'transparent' }}>
      {tick}
      <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minWidth: 0, paddingLeft: 8, paddingRight: 8 }}>{words}</div>
      {moves}
    </div>
  )
}

/** The review's own words and its findings, by severity. */
export function Findings({ state, store, onSend }: { state: ChangesState; store: ChangesStore; onSend: (message: Message) => void }) {
  const pane = state.pane
  const found = pane?.found
  const working = state.view?.work ?? []
  const fix = async (ids: readonly string[] | 'all') => {
    const message = await store.fixMessage(ids)
    if (message) onSend(message)
  }
  const stands = new Set(standing(found ?? null, state.dismissed, []).map(entry => entry.at))
  const out = new Set(outOfDate(pane ?? null, state.inspect))
  const inset = (children: ReactNode) => <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 8, paddingRight: 4 }}>{children}</div>
  return (
    <Item>
      <div testId="findings" style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingTop: 12 }}>
        {inset(<Text size="xs" weight={600} tone="muted">Review</Text>)}
        {pane?.running && inset(
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
            <Text tone="muted">The review is running…</Text>
            <PressButton testId="stop-review" onPress={() => void store.stopReview()}>Stop the review</PressButton>
          </div>,
        )}
        {state.reviewProblem && inset(<Text testId="review-problem" tone="danger">{state.reviewProblem}</Text>)}
        {found?.failed && inset(<Text tone="danger">{found.failed}</Text>)}
        {found && !found.failed && (
          <>
            {inset(<Text size="xs" tone="subtle">{found.standing}</Text>)}
            {stands.size === 0 && inset(<Text tone="muted">{found.findings.length === 0 ? 'No defects found.' : 'Every finding is dismissed.'}</Text>)}
            {stands.size > 0 && inset(
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
                <PressButton testId="fix-all" onPress={() => void fix('all')}>{`Fix ${stands.size} with Vivianne`}</PressButton>
                {state.chosen.length > 0 && <PressButton testId="fix-ticked" onPress={() => void fix(state.chosen)}>{`Fix ${state.chosen.length} ticked`}</PressButton>}
              </div>,
            )}
            {SEVERITIES.map(severity => {
              const group = found.findings.map((finding, at) => ({ finding, at })).filter(entry => entry.finding.severity === severity && stands.has(entry.at))
              if (group.length === 0) return null
              return (
                <div key={severity} testId={`group-${severity}`} style={{ display: 'flex', flexDirection: 'column', gap: 2, paddingTop: 6 }}>
                  {inset(<Text size="xs" weight={600} tone="muted">{`${severity} (${group.length})`}</Text>)}
                  {group.map(({ finding, at }) => {
                    const id = findingId(finding)
                    const exists = !!finding.path && working.some(file => file.path === finding.path)
                    return (
                      <FindingLine
                        key={at}
                        id={String(at)}
                        finding={finding}
                        old={!!finding.path && out.has(finding.path)}
                        ticked={state.chosen.includes(id)}
                        onTick={() => store.tickFinding(id)}
                        onShow={exists ? () => store.pick({ of: 'work', path: finding.path! }) : undefined}
                        onFix={() => void fix([id])}
                        onDismiss={() => store.dismiss(id)}
                      />
                    )
                  })}
                </div>
              )
            })}
          </>
        )}
      </div>
    </Item>
  )
}
