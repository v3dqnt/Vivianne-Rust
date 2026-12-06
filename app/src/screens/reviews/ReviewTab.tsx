// A second model's review of the pull request, and the findings that can be sent back to the author's thread.
import { useEffect } from 'react'
import { PressButton, Row } from '../../ui/button'
import { paper, raised } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Reply } from '../chat/Reply'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const POLL = 2000

export function ReviewTab({ state, store }: { state: ReviewsState; store: ReviewsStore }) {
  const look = useLook()
  const { colors } = look
  const running = state.pane !== null && 'value' in state.pane && state.pane.value.running
  useEffect(() => {
    if (!running) return
    const timer = setInterval(() => void store.readPane(), POLL)
    return () => clearInterval(timer)
  }, [running, store])
  return (
    <Loaded read={state.pane}>
      {pane => (
        <>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8 }}>
            {pane.running ? (
              <>
                <Text tone="muted">The review is running…</Text>
                <PressButton testId="stop-review" onPress={store.stopReview}>Stop the review</PressButton>
              </>
            ) : !pane.reviewerChosen ? (
              <Text tone="subtle">Choose a reviewer model in Settings, under Source control.</Text>
            ) : pane.automatic ? (
              <Text tone="subtle">Reviews start by themselves.</Text>
            ) : (
              <PressButton testId="start-review" onPress={store.startReview}>{pane.found ? 'Review again with LLM' : 'Review with LLM'}</PressButton>
            )}
            {pane.guides && <PressButton testId="explain" kind="quiet" onPress={store.explain}>{state.busy === 'Explaining' ? 'Explaining…' : 'Explain this change'}</PressButton>}
          </div>
          {state.explanation && ('value' in state.explanation ? <Reply source={state.explanation.value} /> : 'problem' in state.explanation && <Text tone="danger">{state.explanation.problem}</Text>)}
          {pane.found && (
            <>
              <Text size="xs" tone="subtle">{pane.found.standing}</Text>
              {pane.found.failed && <Text tone="danger">{pane.found.failed}</Text>}
              {!pane.found.failed && pane.found.findings.length === 0 && <Text tone="muted">No defects found.</Text>}
              {pane.found.findings.map((finding, at) => {
                const ticked = state.chosen.includes(at)
                return (
                  <div key={at} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4, padding: 10, borderRadius: radius.composer, backgroundColor: ticked ? colors.surface3 : look.dark ? colors.surface2 : paper(look), boxShadow: raised(look.dark) }}>
                    <Row testId={`finding-${at}`} label={`${finding.severity} ${finding.location}`} selected={ticked} onPress={() => store.tick(at)}>
                      <Text tone={ticked ? 'accent' : 'subtle'}>{ticked ? 'Chosen' : 'Choose'}</Text>
                      <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                        <Text weight={600} oneLine>{`${finding.severity}  ${finding.location}`}</Text>
                      </div>
                    </Row>
                    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 8, paddingRight: 8 }}>
                      <Text tone="muted">{finding.text}</Text>
                    </div>
                  </div>
                )
              })}
              {state.chosen.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0 }}>
                  <PressButton testId="send-findings" kind="primary" onPress={store.sendFindings}>{`Send ${state.chosen.length} to the thread`}</PressButton>
                </div>
              )}
            </>
          )}
        </>
      )}
    </Loaded>
  )
}
