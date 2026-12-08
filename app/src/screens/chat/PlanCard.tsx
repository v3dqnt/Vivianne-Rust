// A plan, presented: the whole plan in a card of its own, what the advisor made of it beside it, and, when it is the one
// waiting for the person's word, its approval. It stands alone in the transcript; it is never folded into a run of tools.
import type { ToolItem } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Spinner } from '../../ui/spinner'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Panel } from './Panel'
import { Reply } from './Reply'
import type { ThreadStore } from './store'

interface Review {
  verdict: string
  points: string[]
  needs: string[]
}

/** How the advisor's answer reads on the card. */
const VERDICTS: Record<string, { label: string; tone: 'good' | 'warn' | 'plain' }> = {
  approve: { label: 'Reviewed by the advisor', tone: 'good' },
  revise: { label: 'Open points from the advisor', tone: 'warn' },
  open: { label: 'Not fully reviewed', tone: 'warn' },
  need_facts: { label: 'The advisor needs facts', tone: 'warn' },
  not_reviewed: { label: 'Not reviewed', tone: 'plain' },
}

const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((v): v is string => typeof v === 'string') : [])

/** The plan and its review, read from what the call sent and what it reported. */
export function planOf(tool: ToolItem): { plan: string; review: Review | null } {
  const args = (tool.args ?? {}) as { plan?: unknown }
  const advisor = ((tool.details ?? {}) as { advisor?: { verdict?: unknown; points?: unknown; needs?: unknown } }).advisor
  const review = advisor && typeof advisor.verdict === 'string' ? { verdict: advisor.verdict, points: strings(advisor.points), needs: strings(advisor.needs) } : null
  return { plan: typeof args.plan === 'string' ? args.plan : '', review }
}

export function PlanCard({ tool, waiting, store }: { tool: ToolItem; waiting: boolean; store: ThreadStore }) {
  const { colors } = useLook()
  const { plan, review } = planOf(tool)
  const running = tool.output === null
  const verdict = review ? VERDICTS[review.verdict] ?? VERDICTS.not_reviewed! : null
  const mark = verdict?.tone === 'good' ? colors.success : verdict?.tone === 'warn' ? colors.warning : colors.inkSubtle
  const notes = review ? (review.points.length > 0 ? review.points : review.needs) : []
  return (
    <Panel
      testId={`plan-card-${tool.id}`}
      icon="file"
      tone={waiting ? 'warn' : 'accent'}
      label={waiting ? 'Plan, waiting for your approval' : 'Plan'}
      arriving={waiting}
      aside={
        running ? (
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
            <Spinner color={colors.accentText} size={14} />
            <Text testId="plan-review" size="xs" tone="muted">Advisor reviewing the plan…</Text>
          </div>
        ) : (
          verdict && (
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Icon name={verdict.tone === 'good' ? 'ok' : verdict.tone === 'warn' ? 'warning' : 'info'} color={mark} size={14} />
              <Text testId="plan-review" size="xs" tone="muted">{verdict.label}</Text>
            </div>
          )
        )
      }
    >
      <Reply source={plan} />
      {notes.length > 0 && (
        <div testId="plan-points" style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 12, borderRadius: radius.control, backgroundColor: colors.recess }}>
          <Text size="xs" tone="muted" weight={600}>{review && review.points.length > 0 ? 'The advisor’s points' : 'What the advisor still needs'}</Text>
          {notes.map((note, at) => <Text key={at} size="sm">{`• ${note}`}</Text>)}
        </div>
      )}
      {waiting && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8, paddingTop: 4 }}>
          <PressButton testId="plan-approve" kind="primary" onPress={store.approvePlan}>Approve and carry it out</PressButton>
          <PressButton testId="plan-more" kind="quiet" onPress={store.keepPlanning}>Keep planning</PressButton>
          <Text size="xs" tone="muted">Nothing has been changed yet.</Text>
        </div>
      )}
    </Panel>
  )
}
