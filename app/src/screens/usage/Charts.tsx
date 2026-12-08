// The graphs: processed tokens and estimated cost day by day, and how much of each day came from a cache. Each graph's
// bars or areas are one drawing: the window is laid out again on every frame, and a box per bar (or per slice of an
// area) made the page cost several frames' time to draw.
import { memo, useMemo, useState, type ReactNode } from 'react'
import type { UsagePage, UsagePoint } from '../../bridge'
import { Text, Tip } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card, Note, Side, Title } from './parts'

const HEIGHT = 180
/** Each day's width inside a drawing, which is stretched to the graph's width. */
const DAY = 100

/** What a graph draws: one picture, tinted in one colour. Its shapes are worked out once, so a pointer moving over the
 * graph redraws the band under the pointer and the tip, not every day. */
interface Layer {
  source: string
  ink: string
}

const picture = (days: number, shapes: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${days * DAY} ${HEIGHT}" preserveAspectRatio="none">${shapes}</svg>`

/** A bar a day, its share of the graph's top. */
function bars(shares: number[]): string {
  const shapes = shares.map((share, at) => {
    if (share <= 0) return ''
    const tall = Math.max(1, share * HEIGHT)
    return `<rect x="${at * DAY + DAY * 0.1}" y="${HEIGHT - tall}" width="${DAY * 0.8}" height="${tall}"/>`
  })
  return picture(shares.length, shapes.join(''))
}

/** An area drawn straight from day to day (a smooth curve would dip below zero between quiet days), lightly filled,
 * with a firmer line along its top. */
function area(shares: number[], fill: number): string {
  const top = shares.map((share, at) => [at * DAY + DAY / 2, HEIGHT - share * HEIGHT] as const)
  const first = top[0]?.[1] ?? HEIGHT
  const last = top.at(-1)?.[1] ?? HEIGHT
  const edge: (readonly [number, number])[] = [[0, first], ...top, [shares.length * DAY, last]]
  const line = (points: (readonly [number, number])[]) => points.map(([x, y]) => `${x},${y}`).join(' ')
  // The line is a band 1.5 high under the top edge, so stretching the picture sideways keeps it as thick.
  const under = edge.map(([x, y]) => [x, Math.min(HEIGHT, y + 1.5)] as const).reverse()
  return picture(shares.length, `<polygon points="0,${HEIGHT} ${line(edge)} ${shares.length * DAY},${HEIGHT}" fill-opacity="${fill}"/><polygon points="${line(edge)} ${line(under)}"/>`)
}

/** The drawings, filling the graph. Memoized: they change with the figures, never with the pointer. */
const Drawn = memo(function Drawn({ layers, tall }: { layers: Layer[]; tall: number }) {
  return (
    <>
      {layers.map((layer, at) => (
        <svg key={at} source={layer.source} style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: tall, color: layer.ink }} />
      ))}
    </>
  )
})

/** A titled graph: its value axis at the left, its drawing, a column per day that says itself under the pointer, and
 * some of the days named underneath. */
function Graph({ id, title, said, marks, points, layers, tip, children, wide }: {
  id: string
  title: string
  said: string
  marks: UsagePage['axes']['tokens']
  points: UsagePoint[]
  layers: Layer[]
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
  const tall = HEIGHT * scale
  return (
    <Card wide={wide}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
        <Title>{title}</Title>
        <Note>{said}</Note>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 8, height: tall }}>
        <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between', alignItems: 'end', flexShrink: 0, width: axis }}>
          {marks.map(mark => <Text key={mark.value} size="label" tone="subtle">{mark.label}</Text>)}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', position: 'relative', flexGrow: 1, flexBasis: 0, minWidth: 0, height: tall }}>
          <Drawn layers={layers} tall={tall} />
          {/* Over the drawing: the one under the pointer is tinted, faintly enough that its bar shows through. */}
          {points.map((point, at) => (
            <div key={at} testId={`${id}-${at}`} onMouseEnter={() => setOver(at)} onMouseLeave={() => setOver(now => (now === at ? null : now))} style={{ display: 'flex', flexDirection: 'column', justifyContent: 'end', flexGrow: 1, flexBasis: 0, minWidth: 0, backgroundColor: over === at ? `${colors.ink}12` : 'transparent' }}>
              {over === at && <Tip testId={`${id}-tip`}>{`${point.label} · ${tip(point)}`}</Tip>}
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
    tokens: [{ source: bars(points.map(point => point.processed / tokens)), ink: colors.accentText }],
    cost: [{ source: bars(points.map(point => point.cost / cost)), ink: colors.accentText }],
    split: [
      { source: area(points.map(point => point.processed / tokens), 0.18), ink: colors.accentText },
      { source: area(points.map(point => point.cached / tokens), 0.28), ink: colors.inkMuted },
    ],
  }), [points, tokens, cost, colors.accentText, colors.inkMuted])
  return (
    <>
      <Side>
      <Graph id="tokens" wide={420} title="Tokens by day" said="Processed tokens, cache included." marks={axes.tokens} points={points} layers={drawn.tokens}
        tip={point => `Processed tokens: ${point.said.processed}`} />
      <Graph id="cost" wide={420} title="Cost by day" said="Estimated, in US dollars. Requests without a price count as nothing here." marks={axes.cost} points={points} layers={drawn.cost}
        tip={point => `Estimated cost: ${point.said.cost}`} />
      </Side>
      <Graph id="split" title="Cached against processed" said="How much of each day was read from a cache." marks={axes.tokens} points={points} layers={drawn.split}
        tip={point => `Processed: ${point.said.processed} · Read from cache: ${point.said.cached}`}>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 16 }}>
          <Key name="Processed" ink={colors.accentText} />
          <Key name="Read from cache" ink={colors.inkMuted} />
        </div>
      </Graph>
    </>
  )
}
