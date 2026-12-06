// A reply's words and the cards it holds: passages it drew on, a recommendation with its alternatives, and charts.
import type { ReactNode } from 'react'
import { replyParts, type Passages, type Recommendation } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Clipped, Text } from '../../ui/text'
import { paper, raised, sunk } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import { ChartCard } from './ChartCard'
import { Reply } from './Reply'
import type { ThreadState, ThreadStore } from './store'

export function Cards({ source, index, cards, store }: { source: string; index: number; cards: ThreadState['cards']; store: ThreadStore }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12, minWidth: 0 }}>
      {replyParts(source).map((part, at) => {
        const id = `${index}-${at}`
        if (part.kind === 'text') return <Reply key={id} source={part.value} />
        if (part.kind === 'context') return <Used key={id} found={part.value} />
        if (part.kind === 'chart') return <ChartCard key={id} id={`chart-${id}`} found={part.value} />
        return <Choosing key={id} id={`card-${id}`} found={part.value} state={cards[`card-${id}`]} store={store} />
      })}
    </div>
  )
}

export function Card({ children, testId }: { children: ReactNode; testId?: string }) {
  const look = useLook()
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: 520, overflow: 'hidden', borderRadius: radius.composer, backgroundColor: paper(look), boxShadow: raised(look.dark) }}>
      {children}
    </div>
  )
}

const plural = (count: number, one: string) => `${count} ${one}${count === 1 ? '' : 's'}`

function Used({ found }: { found: Passages }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Text weight={600}>{found.title || 'Passages used'}</Text>
        <div style={{ display: 'flex', paddingLeft: 6, paddingRight: 6, borderRadius: radius.tab, backgroundColor: colors.surface2 }}>
          <Text tone="muted">{String(found.chunks.length)}</Text>
        </div>
      </div>
      {found.chunks.map((chunk, at) => (
        <Card key={at}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 12, paddingRight: 12, paddingTop: 10, paddingBottom: 2 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Clipped weight={500}>{chunk.title}</Clipped>
            </div>
            <Text tone="subtle">{plural([...chunk.body].length, 'character')}</Text>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8 }}>
            <Text tone="muted">{chunk.body}</Text>
          </div>
          {chunk.source !== '' && (
            <div style={{ display: 'flex', flexDirection: 'row', paddingLeft: 12, paddingRight: 12, paddingBottom: 10 }}>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, paddingLeft: 10, paddingRight: 10, paddingTop: 3, paddingBottom: 3, borderRadius: 999, backgroundColor: colors.surface2 }}>
                <Icon name="file" color={colors.inkMuted} size={12} />
                <Text size="xs" tone="muted">{chunk.source}</Text>
              </div>
            </div>
          )}
        </Card>
      ))}
    </div>
  )
}

const SURE = ['No signal', 'Low confidence', 'Needs review', 'High confidence']
const sure = (level: number) => SURE[Math.min(level, SURE.length - 1)]!

/** Three bars, filled up to `level`; the words beside it say the same. */
function Meter({ level }: { level: number }) {
  const { colors } = useLook()
  const tone = level === 0 ? colors.inkSubtle : level < 3 ? colors.warning : colors.success
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, gap: 2 }}>
      {[0, 1, 2].map(bar => <div key={bar} style={{ width: 4, height: 10, borderRadius: 2, backgroundColor: bar < level ? tone : colors.hairlineStrong }} />)}
    </div>
  )
}

function Choosing({ id, found, state, store }: { id: string; found: Recommendation; state: ThreadState['cards'][string] | undefined; store: ThreadStore }) {
  const { colors, dark } = useLook()
  const selected = Math.min(state?.selected ?? 0, found.options.length - 1)
  const active = found.options[selected]!
  const open = state?.open ?? false
  const several = found.options.length > 1
  return (
    <Card testId={id}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 14, paddingRight: 14, paddingTop: 12, paddingBottom: 12 }}>
        <Text size="base" weight={500}>{found.question}</Text>
        <Text tone="muted">{active.body || active.short}</Text>
      </div>
      {open && several && (
        <div style={{ display: 'flex', flexDirection: 'column', marginLeft: 8, marginRight: 8, padding: 6, borderRadius: radius.surface, backgroundColor: colors.recess, boxShadow: sunk(dark) }}>
          <div style={{ display: 'flex', paddingLeft: 8, paddingBottom: 2 }}>
            <Text size="xs" tone="subtle">Other options</Text>
          </div>
          {found.options.map((option, at) =>
            at === selected ? null : (
              <Row key={at} testId={`${id}-option-${at}`} label={`${option.short}, ${sure(option.confidence)}`} onPress={() => store.takeOption(id, at)}>
                <Meter level={option.confidence} />
                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                  <Text oneLine>{option.short}</Text>
                </div>
                <Text size="xs" tone="subtle">{sure(option.confidence)}</Text>
              </Row>
            ),
          )}
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: 10, paddingLeft: 14, paddingRight: 14, paddingTop: 10, paddingBottom: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <Meter level={active.confidence} />
          <Text tone="muted">{sure(active.confidence)}</Text>
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
          {several && <PressButton testId={`${id}-more`} kind="quiet" selected={open} onPress={() => store.alternatives(id)}>Alternatives</PressButton>}
          <PressButton testId={`${id}-accept`} kind="primary" onPress={() => store.acceptCard(id, `About "${found.question}": go with "${active.short}".`)}>{state?.accepted ? 'Accepted' : 'Accept'}</PressButton>
        </div>
      </div>
    </Card>
  )
}
