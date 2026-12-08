// A year of days as a heatmap, by the day, the week or the running total, with the streaks over it. The days
// themselves are worked out in Rust.
import { memo, useState, type Dispatch, type SetStateAction } from 'react'
import type { UsageAsk, UsageDay, UsagePage } from '../../bridge'
import { Choice } from '../../ui/controls'
import { Text, Tip } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card, Figures, Title } from './parts'

const MODES = [{ id: 'daily', label: 'Daily' }, { id: 'weekly', label: 'Weekly' }, { id: 'cumulative', label: 'Cumulative' }] as const

const CELL = 11
const GAP = 3

/** One day. Memoized, with whether the pointer is on it as a plain flag: moving the pointer redraws the day it left
 * and the day it reached, not the year. */
const Day = memo(function Day({ day, over, most, cell, onOver }: { day: UsageDay; over: boolean; most: number; cell: number; onOver: Dispatch<SetStateAction<string | null>> }) {
  const { colors } = useLook()
  const shade = day.value === 0 ? { backgroundColor: colors.surface2 } : { backgroundColor: colors.accentText, opacity: Math.max(0.2, day.value / most) }
  return (
    <div testId={`day-${day.date}`} onMouseEnter={() => onOver(day.date)} onMouseLeave={() => onOver(now => (now === day.date ? null : now))} style={{ display: 'flex', flexDirection: 'column', width: cell, height: cell, borderRadius: 2, ...shade }}>
      {/* A tip floats from where it stands: below the cell's height, so that it never lies under the pointer. */}
      {over && <div style={{ height: cell, flexShrink: 0 }} />}
      {over && <Tip>{day.tip}</Tip>}
    </div>
  )
})

function Heatmap({ year }: { year: UsagePage['year'] }) {
  const { scale } = useLook()
  const [over, setOver] = useState<string | null>(null)
  const weeks: UsageDay[][] = []
  for (let at = 0; at < year.days.length; at += 7) weeks.push(year.days.slice(at, at + 7))
  const cell = CELL * scale
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: GAP * scale }}>
        {weeks.map((week, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2 * scale }}>
            {week.map(day => <Day key={day.date} day={day} over={over === day.date} most={year.most} cell={cell} onOver={setOver} />)}
          </div>
        ))}
      </div>
      <div style={{ position: 'relative', height: 16 * scale }}>
        {year.months.map(month => (
          <div key={month.week} style={{ position: 'absolute', top: 0, left: month.week * (CELL + GAP) * scale, display: 'flex' }}>
            <Text size="xs" tone="muted">{month.name}</Text>
          </div>
        ))}
      </div>
    </div>
  )
}

export function Year({ year, mode, onMode }: { year: UsagePage['year']; mode: UsageAsk['mode']; onMode: (mode: UsageAsk['mode']) => void }) {
  return (
    <Card>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
        <Title>Activity over a year</Title>
        <Choice testId="mode" options={MODES} value={mode} onPick={onMode} />
      </div>
      <Figures figures={year.figures} />
      <Heatmap year={year} />
    </Card>
  )
}
