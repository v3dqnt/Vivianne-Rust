// The graphs: processed tokens and estimated cost day by day, and how much of each day came from a cache. A bar is one
// box in its day's column: a stretched drawing is not possible here (a picture keeps its own proportions, which squashed
// the bars into a strip), and the columns are there for the pointer anyway.
import { memo, useMemo, useState, type Dispatch, type ReactNode, type SetStateAction } from 'react'
import type { UsagePage, UsagePoint } from '../../bridge'
import { Text, Tip } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LEADING, TYPE } from '../../ui/typeset'
import { Card, Note, Side, Title } from './parts'

const HEIGHT = 180
/** The height a figure on the value axis is centred in. */
const LABEL = 16
/** What a day's bar shows: how tall it is, from 0 to 1, and the part of that read from a cache, if the graph tells them
 * apart. */
interface Bar {
  share: number
  cached?: number
}

/** One day: its bar, and the strip over the graph's height the pointer finds it by. Memoized, with its words only while
 * the pointer is on it, so moving along the graph redraws the day left and the one reached, not every day. */
const Column = memo(function Column({ id, at, said, share, cached, tall, ink, soft, tint, onOver }: { id: string; at: number; said: string | null; share: number; cached?: number; tall: number; ink: string; soft: string; tint: string; onOver: Dispatch<SetStateAction<number | null>> }) {
  // A day with anything at all shows, however small beside the busiest.
  const height = (of: number) => (of > 0 ? Math.max(2, Math.min(1, of) * tall) : 0)
  return (
    <div testId={`${id}-${at}`} onMouseEnter={() => onOver(at)} onMouseLeave={() => onOver(now => (now === at ? null : now))} style={{ display: 'flex', flexDirection: 'column', justifyContent: 'end', flexGrow: 1, flexBasis: 0, minWidth: 0, height: tall, paddingLeft: 1, paddingRight: 1, backgroundColor: 'transparent' }}>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'end', flexShrink: 0, pointerEvents: 'none', height: height(share), borderTopLeftRadius: 2, borderTopRightRadius: 2, backgroundColor: cached === undefined ? (said !== null ? tint : ink) : soft }}>
        {cached !== undefined && <div style={{ flexShrink: 0, pointerEvents: 'none', height: height(cached), backgroundColor: said !== null ? tint : ink }} />}
      </div>
      {said !== null && <Tip testId={`${id}-tip`} side="top">{said}</Tip>}
    </div>
  )
})

/** A titled graph: its value axis at the left, its drawing, a column per day that says itself under the pointer, and
 * some of the days named underneath. */
function Graph({ id, title, said, marks, points, bars, tip, children, wide }: {
  id: string
  title: string
  said: string
  marks: UsagePage['axes']['tokens']
  points: UsagePoint[]
  /** One for each of `points`. */
  bars: Bar[]
  tip: (point: UsagePoint) => string
  /** Drawn under the days. */
  children?: ReactNode
  /** Beside another graph, at least this wide. */
  wide?: number
}) {
  const { colors, scale } = useLook()
  const [over, setOver] = useState<number | null>(null)
  // About five days are named, and none so near the end that its words would run out of the card.
  const step = Math.max(1, Math.ceil(points.length / 5))
  const named = points.map((point, at) => ({ point, at })).filter(({ at }) => at % step === 0 && (at === 0 || points.length - at >= step / 2))
  const axis = 52 * scale
  const tall = HEIGHT * scale
  const top = Math.max(0, ...marks.map(mark => mark.value))
  return (
    <Card wide={wide}>
      {/* Always two lines of words, however they wrap: a row of cards is measured with each note on one line, so a note that wraps overflowed its card, and the graphs of neighbours sat on different lines. */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
        <Title>{title}</Title>
        <div style={{ display: 'flex', flexDirection: 'column', minHeight: 2 * Math.round(TYPE.label * LEADING.label * scale) }}>
          <Note>{said}</Note>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 8, height: tall }}>
        {/* Each figure is centred on its own height, which is where its bar ends. */}
        <div style={{ position: 'relative', flexShrink: 0, width: axis, height: tall }}>
          {marks.map(mark => (
            <div key={mark.value} style={{ position: 'absolute', right: 0, top: tall - (top > 0 ? mark.value / top : 0) * tall - LABEL / 2, height: LABEL, display: 'flex', alignItems: 'center' }}>
              <Text size="label" tone="subtle">{mark.label}</Text>
            </div>
          ))}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', position: 'relative', flexGrow: 1, flexBasis: 0, minWidth: 0, height: tall }}>
          {points.map((point, at) => <Column key={at} id={id} at={at} said={over === at ? `${point.label} · ${tip(point)}` : null} share={bars[at]?.share ?? 0} cached={bars[at]?.cached} tall={tall} ink={colors.inkSubtle} soft={colors.surface3} tint={colors.ink} onOver={setOver} />)}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', paddingLeft: axis + 8, paddingTop: LABEL / 2 }}>
        {named.map(({ point, at }) => (
          <div key={at} style={{ display: 'flex', flexGrow: Math.min(step, points.length - at), flexBasis: 0, minWidth: 0 }}>
            <Text size="label" tone="subtle">{point.label}</Text>
          </div>
        ))}
      </div>
      {children}
    </Card>
  )
}

function Key({ name, ink }: { name: string; ink: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
      <div style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: ink }} />
      <Note>{name}</Note>
    </div>
  )
}

export function Charts({ page }: { page: UsagePage }) {
  const { colors } = useLook()
  const { points, axes } = page
  const tokens = Math.max(1, axes.tokens[0]?.value ?? 0)
  const cost = axes.cost[0]?.value || 1
  const drawn = useMemo(() => ({
    tokens: points.map(point => ({ share: point.processed / tokens })),
    cost: points.map(point => ({ share: point.cost / cost })),
    split: points.map(point => ({ share: point.processed / tokens, cached: point.cached / tokens })),
  }), [points, tokens, cost])
  return (
    <div testId="charts" style={{ display: 'flex', flexDirection: 'column', gap: 14, flexShrink: 0, width: '100%' }}>
      <Side>
      <Graph id="tokens" wide={420} title="Tokens by day" said="Processed tokens, cache included." marks={axes.tokens} points={points} bars={drawn.tokens}
        tip={point => `Processed tokens: ${point.said.processed}`} />
      <Graph id="cost" wide={420} title="Cost by day" said="Estimated, in US dollars. Requests without a price count as nothing here." marks={axes.cost} points={points} bars={drawn.cost}
        tip={point => `Estimated cost: ${point.said.cost}`} />
      </Side>
      <Graph id="split" title="Cached against processed" said="How much of each day was read from a cache." marks={axes.tokens} points={points} bars={drawn.split}
        tip={point => `Processed: ${point.said.processed} · Read from cache: ${point.said.cached}`}>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 16 }}>
          <Key name="Processed" ink={colors.surface3} />
          <Key name="Read from cache" ink={colors.inkSubtle} />
        </div>
      </Graph>
    </div>
  )
}
