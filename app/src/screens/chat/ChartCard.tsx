// A chart as a card the width of the text: its title, the picture with its axes, and the numbers as words so they can be
// read without the picture. Bars and lines stand on a y axis with grid lines and a label under each point; the pointer
// on a point says its label and value. A pie has the picture on the left and every slice, its value and its share on
// the right; the pointer on a row lifts its slice.
import { useState } from 'react'
import type { Chart, Look } from '../../bridge'
import { useFit } from '../../ui/code'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Card } from './Cards'
import { wash } from './Panel'

/** Height of the plot, before scaling, and the width kept for the y axis's numbers. */
const PLOT = 200
const AXIS = 48
const PIE = 196

/** A value as it is written: two decimals at most, no trailing zeros. */
const written = (value: number) => String(Number(value.toFixed(2)))

/** An axis number: thousands and millions shortened, so the axis stays narrow. */
function compact(value: number): string {
  const size = Math.abs(value)
  if (size >= 1e6) return `${written(value / 1e6)}M`
  if (size >= 1e4) return `${written(value / 1e3)}K`
  return written(value)
}

/** Round axis values from at or below `low` to at or above `high`, about five of them, at a step of 1, 2 or 5 tens. */
export function niceTicks(low: number, high: number): number[] {
  const span = high - low || Math.abs(high) || 1
  const rough = span / 4
  const power = 10 ** Math.floor(Math.log10(rough))
  const step = [1, 2, 5, 10].map(m => m * power).find(s => s >= rough)!
  const first = Math.floor(low / step) * step
  const last = Math.ceil(high / step) * step
  const ticks: number[] = []
  for (let tick = first; tick <= last + step / 2; tick += step) ticks.push(Number(tick.toFixed(10)))
  return ticks
}

/** One colour for each slice, repeating only past eight. */
const slicesOf = (colors: Look['colors']) => [colors.accent, colors.success, colors.warning, colors.danger, '#38bdf8', '#c084fc', '#f472b6', colors.inkMuted]

const withUnit = (found: Chart, value: number) => `${written(value)}${found.unit ? ` ${found.unit}` : ''}`

function Readout({ found, at }: { found: Chart; at: number | null }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minWidth: 0 }}>
      {found.title !== '' && <Clipped weight={600}>{found.title}</Clipped>}
      <div style={{ display: 'flex', flexGrow: 1 }} />
      <div testId="chart-readout" style={{ display: 'flex', minWidth: 0, flexShrink: 0 }}>
        <Text size="xs" tone="muted">{at === null ? ' ' : `${found.labels[at]}: ${withUnit(found, found.values[at]!)}`}</Text>
      </div>
    </div>
  )
}

/** Bars and a line: the same plot, the same axes and columns that take the pointer. */
function Plot({ id, found }: { id: string; found: Chart }) {
  const { colors, scale } = useLook()
  const [hot, setHot] = useState<number | null>(null)
  const { values } = found
  const ticks = niceTicks(Math.min(0, ...values), Math.max(0, ...values))
  const top = ticks[ticks.length - 1]!
  const bottom = ticks[0]!
  const height = PLOT * scale
  const y = (value: number) => ((top - value) / (top - bottom || 1)) * height
  const every = Math.ceil(values.length / 10)
  const line = found.kind === 'line'
  const drawn = () => {
    const points = values.map((value, at) => `${(at + 0.5) * 100},${y(value)}`)
    const base = y(Math.max(bottom, Math.min(0, top)))
    const area = `${points.join(' ')} ${(values.length - 0.5) * 100},${base} 50,${base}`
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${values.length * 100} ${height}" preserveAspectRatio="none"><polygon points="${area}" fill="${colors.accent}" fill-opacity="0.14"/><polyline points="${points.join(' ')}" fill="none" stroke="${colors.accent}" stroke-width="2.5" stroke-linejoin="round"/></svg>`
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16, minWidth: 0 }}>
      <Readout found={found} at={hot} />
      <div style={{ display: 'flex', flexDirection: 'row', minWidth: 0 }}>
        <div style={{ display: 'flex', position: 'relative', width: AXIS, height, flexShrink: 0 }}>
          {ticks.map(tick => (
            <div key={tick} style={{ display: 'flex', position: 'absolute', top: y(tick) - 8 * scale, right: 8, justifyContent: 'end' }}>
              <Text size="xs" tone="subtle">{compact(tick)}</Text>
            </div>
          ))}
        </div>
        <div testId={`${id}-plot`} style={{ display: 'flex', position: 'relative', flexGrow: 1, minWidth: 0, height }}>
          {ticks.map(tick => (
            <div key={tick} style={{ display: 'flex', position: 'absolute', top: y(tick), left: 0, right: 0, height: 1, backgroundColor: tick === 0 ? colors.hairlineStrong : colors.hairline }} />
          ))}
          {line && values.length > 1 && <img src={`data:image/svg+xml;utf8,${encodeURIComponent(drawn())}`} objectFit="fill" style={{ position: 'absolute', top: 0, left: 0, width: '100%', height }} />}
          <div style={{ display: 'flex', flexDirection: 'row', position: 'absolute', top: 0, left: 0, right: 0, height }}>
            {values.map((value, at) => (
              <div
                key={at}
                style={{ display: 'flex', position: 'relative', flexDirection: 'column', alignItems: 'center', flexGrow: 1, flexBasis: 0, minWidth: 0, height, borderRadius: radius.control, backgroundColor: hot === at ? wash(colors.accent) : '#00000000' }}
              >
                {line ? (
                  <div testId={`${id}-dot-${at}`} style={{ display: 'flex', width: hot === at ? 10 : 7, height: hot === at ? 10 : 7, flexShrink: 0, borderRadius: 5, marginTop: y(value) - (hot === at ? 5 : 3.5), backgroundColor: colors.accent }} />
                ) : (
                  <div testId={`${id}-bar-${at}`} style={{ display: 'flex', width: '62%', maxWidth: 56, flexShrink: 0, marginTop: y(Math.max(value, 0)), height: Math.max(Math.abs(y(value) - y(0)), 2), borderTopLeftRadius: 4, borderTopRightRadius: 4, backgroundColor: colors.accent, opacity: hot === null || hot === at ? 1 : 0.55 }} />
                )}
                {/* Over the bar: a box with a ground of its own would take the pointer from the column under it. */}
                <div
                  testId={`${id}-point-${at}`}
                  aria-label={`${found.labels[at]}: ${withUnit(found, value)}`}
                  onMouseEnter={() => setHot(at)}
                  onMouseLeave={() => setHot(current => (current === at ? null : current))}
                  style={{ display: 'flex', position: 'absolute', top: 0, bottom: 0, left: 0, right: 0 }}
                />
              </div>
            ))}
          </div>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', paddingLeft: AXIS, minWidth: 0 }}>
        {found.labels.map((label, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'row', justifyContent: 'center', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
            {at % every === 0 && <Text size="xs" tone={hot === at ? 'ink' : 'subtle'} oneLine>{label}</Text>}
          </div>
        ))}
      </div>
    </div>
  )
}

/** The pie's picture: the slice at `lift` stands out from the rest. */
function pieOf(found: Chart, colors: Look['colors'], lift: number | null): string {
  const size = PIE
  const reach = size / 2 - 10
  const centre = size / 2
  const whole = found.values.reduce((sum, value) => sum + value, 0)
  const palette = slicesOf(colors)
  const at = (share: number, grow = 0) => `${centre + (reach + grow) * Math.sin(share * 2 * Math.PI)},${centre - (reach + grow) * Math.cos(share * 2 * Math.PI)}`
  let from = 0
  const slices = found.values.map((value, index) => {
    const share = value / whole
    const start = from
    from += share
    const fill = palette[index % palette.length]!
    const opacity = lift === null || lift === index ? 1 : 0.4
    const grow = lift === index ? 6 : 0
    if (share <= 0) return ''
    if (share >= 0.9999) return `<circle cx="${centre}" cy="${centre}" r="${reach + grow}" fill="${fill}" fill-opacity="${opacity}"/>`
    return `<path d="M${centre},${centre} L${at(start, grow)} A${reach + grow},${reach + grow} 0 ${share > 0.5 ? 1 : 0} 1 ${at(from, grow)} Z" fill="${fill}" fill-opacity="${opacity}" stroke="${colors.surface1}" stroke-width="1.5"/>`
  })
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}">${slices.join('')}</svg>`
}

/** The picture on the left; each slice's colour, label, value and share on the right, which take the pointer. */
function Pie({ id, found }: { id: string; found: Chart }) {
  const { colors, scale } = useLook()
  const { narrow } = useFit()
  const [hot, setHot] = useState<number | null>(null)
  const palette = slicesOf(colors)
  const whole = found.values.reduce((sum, value) => sum + value, 0)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, minWidth: 0 }}>
      {found.title !== '' && <Clipped weight={600}>{found.title}</Clipped>}
      <div style={{ display: 'flex', flexDirection: narrow ? 'column' : 'row', alignItems: narrow ? 'center' : 'start', gap: 20, minWidth: 0 }}>
        <img testId={`${id}-pie`} src={`data:image/svg+xml;utf8,${encodeURIComponent(pieOf(found, colors, hot))}`} objectFit="contain" style={{ width: PIE * scale, height: PIE * scale, flexShrink: 0 }} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, maxWidth: 420, ...(narrow ? { width: '100%' } : {}), gap: 2 }}>
          {found.labels.map((label, at) => (
            <div
              key={at}
              style={{ display: 'flex', position: 'relative', flexDirection: 'row', alignItems: 'center', gap: 10, minWidth: 0, paddingLeft: 10, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.control, backgroundColor: hot === at ? wash(palette[at % palette.length]!) : '#00000000' }}
            >
              <div style={{ display: 'flex', width: 10, height: 10, flexShrink: 0, borderRadius: 5, backgroundColor: palette[at % palette.length]! }} />
              <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                <Clipped>{label}</Clipped>
              </div>
              <Text tone="muted">{withUnit(found, found.values[at]!)}</Text>
              <div style={{ display: 'flex', width: 52, justifyContent: 'end', flexShrink: 0 }}>
                <Text weight={600}>{`${written((found.values[at]! / whole) * 100)}%`}</Text>
              </div>
              <div
                testId={`${id}-slice-${at}`}
                aria-label={`${label}: ${withUnit(found, found.values[at]!)}, ${written((found.values[at]! / whole) * 100)} percent`}
                onMouseEnter={() => setHot(at)}
                onMouseLeave={() => setHot(current => (current === at ? null : current))}
                style={{ display: 'flex', position: 'absolute', top: 0, bottom: 0, left: 0, right: 0 }}
              />
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}

export function ChartCard({ id, found }: { id: string; found: Chart }) {
  return (
    <Card testId={id}>
      <div style={{ display: 'flex', flexDirection: 'column', padding: 16, minWidth: 0 }}>
        {found.kind === 'pie' ? <Pie id={id} found={found} /> : <Plot id={id} found={found} />}
      </div>
    </Card>
  )
}
