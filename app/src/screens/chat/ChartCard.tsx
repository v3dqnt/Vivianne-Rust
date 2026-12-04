// A chart as a card: its title, the picture, and under it every label with its value as text, so the numbers can be
// read without the picture.
import type { Chart, Look } from '../../bridge'
import { Clipped, Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card } from './Cards'

const WIDTH = 494
const HEIGHT = 180

/** A value as it is written beside its label: two decimals at most, no trailing zeros. */
const written = (value: number) => String(Number(value.toFixed(2)))

/** Bars and the line stand on zero, which sits inside the picture when values go below it. */
function scale(values: number[]) {
  const top = Math.max(0, ...values)
  const bottom = Math.min(0, ...values)
  return (value: number) => 6 + ((top - value) / (top - bottom || 1)) * (HEIGHT - 12)
}

function picture({ kind, values }: Chart, colors: Look['colors']): string {
  const y = scale(values)
  const step = WIDTH / values.length
  let drawn = ''
  if (kind === 'bar') {
    drawn = values.map((value, at) => `<rect x="${at * step + step * 0.15}" y="${Math.min(y(value), y(0))}" width="${step * 0.7}" height="${Math.max(Math.abs(y(value) - y(0)), 1)}" rx="3" fill="${colors.accent}"/>`).join('')
  } else if (kind === 'line') {
    const points = values.map((value, at) => [at * step + step / 2, y(value)])
    drawn = `<polyline points="${points.map(point => point.join(',')).join(' ')}" fill="none" stroke="${colors.accent}" stroke-width="2"/>`
    drawn += points.map(([x, at]) => `<circle cx="${x}" cy="${at}" r="3" fill="${colors.accent}"/>`).join('')
  } else {
    const slices = [colors.accent, colors.success, colors.warning, colors.danger, colors.inkMuted]
    const whole = values.reduce((sum, value) => sum + value, 0)
    const radius = HEIGHT / 2 - 6
    const at = (share: number) => `${WIDTH / 2 + radius * Math.sin(share * 2 * Math.PI)},${HEIGHT / 2 - radius * Math.cos(share * 2 * Math.PI)}`
    let from = 0
    drawn = values
      .map((value, index) => {
        const share = value / whole
        const start = from
        from += share
        const fill = slices[index % slices.length]
        if (share >= 0.9999) return `<circle cx="${WIDTH / 2}" cy="${HEIGHT / 2}" r="${radius}" fill="${fill}"/>`
        return `<path d="M${WIDTH / 2},${HEIGHT / 2} L${at(start)} A${radius},${radius} 0 ${share > 0.5 ? 1 : 0} 1 ${at(from)} Z" fill="${fill}"/>`
      })
      .join('')
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${HEIGHT}">${drawn}</svg>`
}

export function ChartCard({ id, found }: { id: string; found: Chart }) {
  const { colors } = useLook()
  return (
    <Card testId={id}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12 }}>
        {found.title !== '' && <Clipped weight={500}>{found.title}</Clipped>}
        <img src={`data:image/svg+xml;utf8,${encodeURIComponent(picture(found, colors))}`} objectFit="contain" style={{ width: '100%', height: HEIGHT }} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', borderTopWidth: 1, borderColor: colors.hairline }}>
        {found.labels.map((label, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', gap: 12, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Clipped>{label}</Clipped>
            </div>
            <Text tone="muted">{found.unit ? `${written(found.values[at]!)} ${found.unit}` : written(found.values[at]!)}</Text>
          </div>
        ))}
      </div>
    </Card>
  )
}
