// A second model's review of the pull request. Its findings are on the diff, under their lines, in Files changed;
// here are its state, the press that starts it, and the findings that point at no line of a changed file.
import { useEffect, useMemo } from 'react'
import type { Message } from '../../bridge'
import { PressButton } from '../../ui/button'
import { findingId, FindingCard } from '../../ui/findings'
import { placeFindings, visibleLines } from '../../ui/findingPlace'
import { Text } from '../../ui/text'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const POLL = 2000

export function ReviewTab({ state, store, detail, onSend }: { state: ReviewsState; store: ReviewsStore; detail: { files: { name: string; diff: string | null }[] }; onSend: (message: Message) => void }) {
  const running = state.pane !== null && 'value' in state.pane && state.pane.value.running
  useEffect(() => {
    if (!running) return
    const timer = setInterval(() => void store.readPane(), POLL)
    return () => clearInterval(timer)
  }, [running, store])
  const found = state.pane && 'value' in state.pane ? state.pane.value.found : null
  const lines = useMemo(() => {
    const out = new Map<string, Set<number>>()
    for (const file of detail.files) if (file.diff) for (const [path, set] of visibleLines(file.diff)) out.set(path, set)
    return out
  }, [detail.files])
  const names = detail.files.map(file => file.name)
  const standing = (found?.findings ?? []).filter(finding => !state.dismissed.includes(findingId(finding)))
  const placement = placeFindings(standing, names, path => lines.get(path))
  const onDiff = standing.length - placement.general.length
  return (
    <Loaded read={state.pane}>
      {pane => (
        <>
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexShrink: 0, gap: 8 }}>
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
          </div>
          {pane.found && (
            <>
              <Text size="xs" tone="subtle">{pane.found.standing}</Text>
              {pane.found.stale && <Text testId="review-older" size="xs" tone="muted">There are newer commits than the ones reviewed, so these findings may be out of date.</Text>}
              {pane.found.failed && <Text tone="danger">{pane.found.failed}</Text>}
              {!pane.found.failed && pane.found.findings.length === 0 && <Text tone="muted">No defects found.</Text>}
              {onDiff > 0 && (
                <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
                  <Text tone="muted">{`${onDiff} ${onDiff === 1 ? 'finding is' : 'findings are'} on the diff.`}</Text>
                  <PressButton testId="show-findings" onPress={() => store.show('files')}>Show them in Files changed</PressButton>
                </div>
              )}
              {placement.general.map(({ finding, index }) => (
                <FindingCard
                  key={index}
                  id={`g${index}`}
                  finding={finding}
                  old={pane.found?.stale}
                  onFix={() => void store.fixMessage([findingId(finding)]).then(message => message && onSend(message))}
                  onDismiss={() => store.dismiss(findingId(finding))}
                />
              ))}
            </>
          )}
        </>
      )}
    </Loaded>
  )
}
