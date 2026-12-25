// The Usage page: totals, coding agents' limits, the tokens day by day, tables, and a year at a glance. Rust adds
// everything up; this draws it. It reads again when Rust says the figures changed.
import { useEffect, useState } from 'react'
import type { usage, UsageAsk, UsagePage } from '../../bridge'
import { Choice } from '../../ui/controls'
import { Icon } from '../../ui/icon'
import { Scroll, Standing } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Agents } from './Agents'
import { Charts } from './Charts'
import { Card, Heading, Note, Summary } from './parts'
import { Tables } from './Tables'
import { Year } from './Year'

export type UsageCalls = typeof usage

const RANGES = [{ id: 'week', label: '7 days' }, { id: 'month', label: '30 days' }, { id: 'all', label: 'All time' }] as const

/** How often the page looks for something new. */
const LOOK_EVERY = 2000
/** How often the agents' limits are read again while the page is open. */
const LIMITS_EVERY = 60_000

/** The page's blocks. A plain function, not a component, so the scrolling column can open the fragment and draw each block only while it is in view. */
function body(page: UsagePage, ask: UsageAsk, onAsk: (ask: UsageAsk) => void, onRefresh: () => Promise<void>, colors: ReturnType<typeof useLook>['colors']) {
  return (
    <>
      <Summary rows={page.totals} note={page.note} />
      {page.agents.length > 0 && (
        <>
          <Heading title="Coding agents" hint="Limits read live from each agent's account, every minute while this page is open." />
          <Agents agents={page.agents} onRefresh={onRefresh} />
        </>
      )}
      <Heading title="Tokens and cost" hint="Day by day." />
      {page.quiet ? (
        <Card>
          <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 10, paddingTop: 20, paddingBottom: 20 }}>
            <Icon name="chart" color={colors.inkSubtle} size={24} />
            <Text tone="muted">Nothing recorded in this range. Graphs and tables fill in as you chat.</Text>
          </div>
        </Card>
      ) : (
        <>
          <Charts page={page} />
          <Tables models={page.models} days={page.days} />
        </>
      )}
      <Year year={page.year} mode={ask.mode} onMode={mode => onAsk({ ...ask, mode })} />
    </>
  )
}

export function Usage({ calls }: { calls: UsageCalls }) {
  const { colors } = useLook()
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
    }, LOOK_EVERY)
    return () => clearInterval(timer)
  }, [calls, of.reload])
  // Reading the page reads the limits at most once a minute; this keeps them moving while it stays open.
  useEffect(() => {
    const timer = setInterval(() => void of.reload(), LIMITS_EVERY)
    return () => clearInterval(timer)
  }, [of.reload])
  const refresh = async () => {
    await calls.refreshLimits()
    await of.reload()
  }
  return (
    <Scroll span={10}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 16, flexShrink: 0, paddingBottom: 4 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 4 }}>
          <Text size="title" weight={600}>Usage</Text>
          <Text tone="muted">Tokens, cost and limits across your threads and coding agents.</Text>
        </div>
        <Choice testId="range" options={RANGES} value={ask.range} onPick={range => setAsk({ ...ask, range })} />
      </div>
      <Standing of={of} />
      {of.data !== undefined ? body(of.data, ask, setAsk, refresh, colors) : !of.problem && <Note>Reading your usage…</Note>}
    </Scroll>
  )
}
