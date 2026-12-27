// Step two: bring earlier sessions from other coding agents. They are listed as found on this computer, the person ticks
// which to bring from, and each one's sessions in this folder are looked up and imported as threads.
import { memo, useCallback, useEffect, useRef, useState } from 'react'
import { BrandTile } from '../../ui/brand'
import { PressButton } from '../../ui/button'
import { Switch } from '../../ui/controls'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { CodingAgent } from '../../bridge'
import type { OnboardingCalls } from './calls'

/** How many of an agent's newest sessions are brought in. */
const MOST = 20
/** How many are brought in at once: the reading is the Rust side's, so a few at a time is enough to hide the waits. */
const AT_ONCE = 4
/** Rows beyond this many are drawn by a list that draws only those in view. */
const PLAIN = 6
const ROW = 56

const Row = memo(function Row({ agent, on, onChange }: { agent: CodingAgent; on: boolean; onChange: (id: string, on: boolean) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, height: ROW - 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
      <BrandTile id={agent.id} name={agent.name} size={28} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <Text weight={500}>{agent.name}</Text>
        <Text size="xs" tone="subtle">{agent.ready ? agent.status : 'Not set up. Switching it on downloads it.'}</Text>
      </div>
      <Switch testId={`pick-${agent.id}`} label={`Bring sessions from ${agent.name}`} on={on} onChange={value => onChange(agent.id, value)} />
    </div>
  )
})

/** Runs `work` over `items`, `AT_ONCE` at a time; returns how many said they worked. `work` does not throw. */
async function pooled<T>(items: T[], work: (item: T) => Promise<boolean>): Promise<number> {
  let next = 0
  let made = 0
  const lane = async () => {
    while (next < items.length) {
      const item = items[next++]!
      if (await work(item)) made++
    }
  }
  await Promise.all(Array.from({ length: Math.min(AT_ONCE, items.length) }, lane))
  return made
}

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Reports how many threads came in, so the step can say Continue. */
export function ImportStep({ calls, folder, onImported }: { calls: OnboardingCalls; folder: string; onImported: (count: number) => void }) {
  const [agents, setAgents] = useState<CodingAgent[] | null>(null)
  const [chosen, setChosen] = useState<string[]>([])
  const [working, setWorking] = useState(false)
  const [done, setDone] = useState(false)
  const running = useRef(false)
  const [lines, setLines] = useState<string[]>([])
  const [problem, setProblem] = useState<string | null>(null)
  useEffect(() => {
    let alive = true
    calls.agents().then(
      list => {
        if (!alive) return
        // Those set up are picked. One that is not is downloaded only if the person switches it on.
        const here = list.filter(agent => agent.ready || agent.available)
        setAgents([...here.filter(agent => agent.ready), ...here.filter(agent => !agent.ready)])
        setChosen(here.filter(agent => agent.ready).map(agent => agent.id))
      },
      error => alive && setProblem(words(error)),
    )
    return () => {
      alive = false
    }
  }, [])

  // One function for every row, so a row whose switch did not change is not drawn again.
  const toggle = useCallback((id: string, on: boolean) => setChosen(now => (on ? [...now, id] : now.filter(other => other !== id))), [])
  const run = async () => {
    // A ref, not the state: two quick presses both see the same render.
    if (running.current) return
    running.current = true
    setWorking(true)
    setProblem(null)
    setLines([])
    let total = 0
    for (const id of chosen) {
      const agent = agents?.find(agent => agent.id === id)
      const name = agent?.name ?? id
      try {
        if (agent && !agent.ready) await calls.setUp(id)
        // Every folder's: the installed app has no project of its own to look in.
        const found = (await calls.sessions(id, '')).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt)).slice(0, MOST)
        // One session that will not load must not lose the rest.
        let failed = ''
        const made = await pooled(found, async session => {
          try {
            await calls.importSession(id, session, session.cwd || folder)
            return true
          } catch (error) {
            failed = words(error)
            return false
          }
        })
        total += made
        if (failed) setLines(now => [...now, `${name}: ${found.length - made} could not be brought in. ${failed}`])
        setLines(now => [...now, found.length === 0 ? `${name}: no earlier sessions found.` : `${name}: brought in ${made} ${made === 1 ? 'session' : 'sessions'}.`])
      } catch (error) {
        setLines(now => [...now, `${name}: ${words(error)}`])
      }
    }
    setWorking(false)
    setDone(true)
    onImported(total)
  }

  if (!agents) return <Text tone="subtle">{problem ?? 'Looking for coding agents on this computer…'}</Text>
  if (agents.length === 0) return <Text testId="import-none" tone="subtle">No other coding agent was found on this computer. You can import from Settings later.</Text>
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      {agents.length > PLAIN ? (
        <virtual-list estimatedItemHeight={ROW} style={{ display: 'flex', flexDirection: 'column', height: ROW * PLAIN, width: '100%' }}>
          {agents.map(agent => <div key={agent.id} style={{ display: 'flex', flexDirection: 'column', paddingBottom: 6 }}><Row agent={agent} on={chosen.includes(agent.id)} onChange={toggle} /></div>)}
        </virtual-list>
      ) : agents.map(agent => <Row key={agent.id} agent={agent} on={chosen.includes(agent.id)} onChange={toggle} />)}
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId="import" kind="primary" onPress={working || done || chosen.length === 0 ? () => {} : () => void run()}>{working ? 'Importing…' : done ? 'Imported' : 'Find and import sessions'}</PressButton>
      </div>
      {lines.map((line, at) => <Text key={at} size="xs" tone="muted">{line}</Text>)}
      {problem && <Text tone="danger">{problem}</Text>}
    </div>
  )
}
