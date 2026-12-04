// The Usage page: totals, coding agents' limits, the tokens day by day, tables, and a year at a glance. Rust adds
// everything up; this draws it. It reads again when Rust says the figures changed.
import { useEffect, useState } from 'react'
import type { usage, UsageAsk, UsagePage, UsageTable } from '../../bridge'
import { Choice } from '../../ui/controls'
import { Read, Scroll, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

export type UsageCalls = typeof usage

const RANGES = [{ id: 'week', label: '7 days' }, { id: 'month', label: '30 days' }, { id: 'all', label: 'All time' }] as const
const MODES = [{ id: 'daily', label: 'Daily' }, { id: 'weekly', label: 'Weekly' }, { id: 'cumulative', label: 'Cumulative' }] as const

function Bars({ points }: { points: UsagePage['points'] }) {
  const { colors } = useLook()
  const most = Math.max(1, ...points.map(point => point.processed + point.cached))
  const height = (value: number) => Math.round((value / most) * 120)
  const described = points.map(point => `${point.label}: ${point.processed} processed, ${point.cached} cached`).join('; ')
  return (
    <div role="img" aria-label={`Tokens by day. ${described}`} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 2, height: 124 }}>
        {points.map((point, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'column', justifyContent: 'end', flexGrow: 1, height: 124 }}>
            <div style={{ height: height(point.cached), backgroundColor: colors.hairlineStrong }} />
            <div style={{ height: height(point.processed), backgroundColor: colors.accentText }} />
          </div>
        ))}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between' }}>
        <Text size="label" tone="subtle">{points[0]?.label ?? ''}</Text>
        <Text size="label" tone="subtle">{points.at(-1)?.label ?? ''}</Text>
      </div>
    </div>
  )
}

function Table({ table }: { table: UsageTable }) {
  const { colors } = useLook()
  const line = (cells: string[], head: boolean, key: number) => (
    <div key={key} style={{ display: 'flex', flexDirection: 'row', gap: 8, paddingTop: 4, paddingBottom: 4, borderBottomWidth: 1, borderColor: colors.hairline }}>
      {cells.map((cell, at) => (
        <div key={at} style={{ display: 'flex', width: 0, flexGrow: at === 0 ? 2 : 1, justifyContent: at === 0 ? 'start' : 'end' }}>
          <Text size="xs" tone={head ? 'subtle' : 'ink'} weight={head ? 600 : 400} oneLine>{cell}</Text>
        </div>
      ))}
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      {line(table.headers, true, -1)}
      {table.rows.slice(0, 60).map((row, at) => line(row, false, at))}
      {table.rows.length === 0 && <Text size="xs" tone="subtle">Nothing yet.</Text>}
    </div>
  )
}

function Year({ year }: { year: UsagePage['year'] }) {
  const { colors } = useLook()
  const weeks: UsagePage['year']['days'][] = []
  for (let at = 0; at < year.days.length; at += 7) weeks.push(year.days.slice(at, at + 7))
  const shade = (value: number) => (value === 0 || year.most === 0 ? 0.08 : 0.25 + 0.75 * (value / year.most))
  return (
    <div role="img" aria-label={year.figures.map(figure => `${figure.label} ${figure.value}`).join(', ')} style={{ display: 'flex', flexDirection: 'row', gap: 2, overflow: 'hidden' }}>
      {weeks.map((week, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          {week.map(day => <div key={day.date} style={{ width: 10, height: 10, borderRadius: 2, backgroundColor: colors.accentText, opacity: shade(day.value) }} />)}
        </div>
      ))}
    </div>
  )
}

function Figures({ figures }: { figures: { label: string; value: string }[] }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 24 }}>
      {figures.map(figure => (
        <div key={figure.label} style={{ display: 'flex', flexDirection: 'column' }}>
          <Text size="lg" weight={600}>{figure.value}</Text>
          <Text size="xs" tone="subtle">{figure.label}</Text>
        </div>
      ))}
    </div>
  )
}

export function Usage({ calls }: { calls: UsageCalls }) {
  const [ask, setAsk] = useState<UsageAsk>({ range: 'month', mode: 'daily' })
  const of = useResource(() => calls.page(ask), JSON.stringify(ask))
  useEffect(() => {
    let version = calls.version()
    const timer = setInterval(() => {
      const now = calls.version()
      if (now !== version) {
        version = now
        void of.reload()
      }
    }, 2000)
    return () => clearInterval(timer)
  }, [calls, of.reload])
  return (
    <Scroll width={900}>
      <Text size="lg" weight={600}>Usage</Text>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        <Choice testId="range" options={RANGES} value={ask.range} onPick={range => setAsk({ ...ask, range })} />
        <div style={{ display: 'flex', width: 16 }} />
        <Choice testId="mode" options={MODES} value={ask.mode} onPick={mode => setAsk({ ...ask, mode })} />
      </div>
      <Read of={of}>
        {page => (
          <>
            <Section hint={page.note}>
              {page.totals.map((figures, at) => <Figures key={at} figures={figures} />)}
              {page.quiet && <Text tone="subtle">Nothing was used in this time.</Text>}
            </Section>
            {page.agents.map(agent => (
              <Section key={agent.id} title={agent.name} hint={agent.unreported ?? agent.reported ?? undefined}>
                <Text>{agent.spent}</Text>
                {agent.limits.map(limit => <Text key={limit.name} size="xs" tone="muted">{`${limit.name}: ${limit.state}`}</Text>)}
              </Section>
            ))}
            <Section title="Tokens by day" hint="Darker: processed. Pale: read from cache.">
              <Bars points={page.points} />
            </Section>
            <Section title="By model">
              <Table table={page.models} />
            </Section>
            <Section title="By day">
              <Table table={page.days} />
            </Section>
            <Section title="The last year">
              <Figures figures={page.year.figures} />
              <Year year={page.year} />
            </Section>
          </>
        )}
      </Read>
    </Scroll>
  )
}
