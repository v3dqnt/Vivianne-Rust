// One record of the trace in full.
import type { TraceDetail } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Scroll, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

const SHOWN = 20_000

function Written({ title, text, testId }: { title: string; text: string; testId: string }) {
  const { colors } = useLook()
  if (!text) return null
  return (
    <Section title={title}>
      <div testId={testId} role="document" aria-label={text.slice(0, SHOWN)} style={{ display: 'flex', flexDirection: 'column' }}>
        <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 }}>{text.slice(0, SHOWN)}</text>
      </div>
    </Section>
  )
}

export function TraceRecord({ detail, onBack }: { detail: TraceDetail; onBack: () => void }) {
  return (
    <Scroll padding={10}>
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId="trace-back" kind="quiet" onPress={onBack}>Back</PressButton>
      </div>
      <Text weight={600}>{detail.name}</Text>
      {detail.facts.map(fact => <Text key={fact} size="xs" tone="subtle">{fact}</Text>)}
      <Written testId="trace-input" title="Given" text={detail.input} />
      <Written testId="trace-output" title="Came back" text={detail.output} />
    </Scroll>
  )
}
