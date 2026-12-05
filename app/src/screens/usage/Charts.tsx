// The graphs: processed tokens and estimated cost day by day, and how much of each day came from a cache.
import { useState, type ReactNode } from 'react'
import type { UsagePage, UsagePoint } from '../../bridge'
import { Text, Tip } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card, Note, Side, Title } from './parts'

const HEIGHT = 180
/** About how many slices an area is drawn in across the whole graph. */
const SLICES = 240

/** A titled graph: its value axis at the left, a column per day that says itself under the pointer, and some of the
 * days named underneath. */
function Graph({ id, title, said, marks, points, column, tip, children, wide }: {
  id: string
  title: string
  said: string
  marks: UsagePage['axes']['tokens']
  points: UsagePoint[]
  column: (at: number) => ReactNode
  tip: (point: UsagePoint) => string
  /** Drawn under the days. */
  children?: ReactNode
  /** Beside another graph, at least this wide. */
  wide?: number
}) {
  const { colors, scale } = useLook()
  const [over, setOver] = useState<number | null>(null)
  const step = Math.max(1, Math.floor(points.length / 8))
  const named = points.map((point, at) => ({ point, at })).filter(({ at }) => at % step === 0)
  const axis = 52 * scale
  return (
    <Card wide={wide}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
        <Title>{title}</Title>
        <Note>{said}</Note>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 8, height: HEIGHT * scale }}>
        <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between', alignItems: 'end', flexShrink: 0, width: axis }}>
          {marks.map(mark => <Text key={mark.value} size="label" tone="subtle">{mark.label}</Text>)}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minWidth: 0, borderBottomWidth: 1, borderColor: colors.hairline }}>
          {points.map((point, at) => (
            <div key={at} style={{ position: 'relative', display: 'flex', flexDirection: 'column', justifyContent: 'end', flexGrow: 1, flexBasis: 0, minWidth: 0, backgroundColor: over === at ? colors.surface2 : 'transparent' }}>
              {column(at)}
              {/* Over the bar: a box with a ground of its own would take the pointer from the column under it. */}
              <div testId={`${id}-${at}`} onMouseEnter={() => setOver(at)} onMouseLeave={() => setOver(now => (now === at ? null : now))} style={{ position: 'absolute', top: 0, bottom: 0, left: 0, right: 0, display: 'flex', flexDirection: 'column', justifyContent: 'end' }}>
                {over === at && <Tip testId={`${id}-tip`}>{`${point.label} · ${tip(point)}`}</Tip>}
              </div>
            </div>
          ))}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', paddingLeft: axis + 8 }}>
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

function Bar({ share }: { share: number }) {
  const { colors } = useLook()
  const height = share > 0 ? Math.max(1, share * HEIGHT) : 0
  return <div style={{ height: `${(height / HEIGHT) * 100}%`, marginLeft: 1, marginRight: 1, borderTopLeftRadius: 2, borderTopRightRadius: 2, backgroundColor: colors.accentText }} />
}

/** One day's part of the two areas, drawn straight from day to day: a smooth curve would dip below zero between
 * quiet days. */
function Areas({ points, at, top }: { points: UsagePoint[]; at: number; top: number }) {
  const { colors, scale } = useLook()
  const count = Math.min(12, Math.max(1, Math.round(SLICES / points.length)))
  const tall = HEIGHT * scale
  const height = (of: (point: UsagePoint) => number, slice: number) => {
    const here = of(points[at]!)
    // How far from this day's middle, -0.5 to 0.5, and the day on that side.
    const off = (slice + 0.5) / count - 0.5
    const next = points[off < 0 ? at - 1 : at + 1]
    const value = next ? here + (of(next) - here) * Math.abs(off) : here
    return (value / top) * tall
  }
  const area = (value: number, ink: string, fill: number) => value > 0 && (
    <div style={{ position: 'absolute', bottom: 0, left: 0, right: 0, display: 'flex', flexDirection: 'column', height: value }}>
      <div style={{ height: Math.min(1.5, value), backgroundColor: ink }} />
      <div style={{ flexGrow: 1, backgroundColor: ink, opacity: fill }} />
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'row', height: tall }}>
      {Array.from({ length: count }, (_, slice) => (
        <div key={slice} style={{ position: 'relative', flexGrow: 1, flexBasis: 0, height: tall }}>
          {area(height(point => point.processed, slice), colors.accentText, 0.18)}
          {area(height(point => point.cached, slice), colors.inkMuted, 0.28)}
        </div>
      ))}
    </div>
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
  return (
    <>
      <Side>
      <Graph id="tokens" wide={420} title="Tokens by day" said="Processed tokens, cache included." marks={axes.tokens} points={points}
        column={at => <Bar share={points[at]!.processed / tokens} />}
        tip={point => `Processed tokens: ${point.said.processed}`} />
      <Graph id="cost" wide={420} title="Cost by day" said="Estimated, in US dollars. Requests without a price count as nothing here." marks={axes.cost} points={points}
        column={at => <Bar share={points[at]!.cost / cost} />}
        tip={point => `Estimated cost: ${point.said.cost}`} />
      </Side>
      <Graph id="split" title="Cached against processed" said="How much of each day was read from a cache." marks={axes.tokens} points={points}
        column={at => <Areas points={points} at={at} top={tokens} />}
        tip={point => `Processed: ${point.said.processed} · Read from cache: ${point.said.cached}`}>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 16 }}>
          <Key name="Processed" ink={colors.accentText} />
          <Key name="Read from cache" ink={colors.inkMuted} />
        </div>
      </Graph>
    </>
  )
}
