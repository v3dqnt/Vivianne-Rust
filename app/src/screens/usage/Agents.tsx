// The coding agents, as one panel: a list of every agent connected here on the left, each with its tightest limit as a
// small bar, and the picked one's whole account of the range on the right (limits, figures, models). More agents only
// make the list longer. Everything is what the agent itself last said; opening the page starts none of them. Its
// account, email and plan are not shown.
import { useEffect, useState } from 'react'
import { Button } from '@gpuix/react'
import type { AgentUsage } from '../../bridge'
import { BrandTile } from '../../ui/brand'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { SECONDARY, radius, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import { Card, Note } from './parts'

type Limit = AgentUsage['limits'][number]

/** A share that grows from nothing to its size the first time it is drawn, unless motion is turned down. */
function useGrown(): number {
  const { reducedMotion } = useLook()
  const [grown, grow] = useState(reducedMotion ? 1 : 0)
  useEffect(() => {
    if (reducedMotion) return grow(1)
    const began = Date.now()
    const timer = setInterval(() => {
      const t = Math.min(1, (Date.now() - began) / 450)
      grow(1 - (1 - t) ** 3)
      if (t === 1) clearInterval(timer)
    }, 16)
    return () => clearInterval(timer)
  }, [reducedMotion])
  return grown
}

/** `warn`: a limit, amber as it gets close and red once nearly used up. A model's part of the tokens is never a warning. */
function Bar({ share, height = 6, warn = true }: { share: number; height?: number; warn?: boolean }) {
  const { colors } = useLook()
  const used = Math.min(1, Math.max(0, share))
  const grown = useGrown()
  const ink = !warn ? colors.accentText : used > 0.85 ? colors.danger : used > 0.7 ? colors.warning : colors.accentText
  return (
    <div role="img" aria-label={`${Math.round(used * 100)}% used`} style={{ display: 'flex', height, borderRadius: height / 2, backgroundColor: colors.recess }}>
      <div style={{ height, width: `${used * grown * 100}%`, borderRadius: height / 2, backgroundColor: ink }} />
    </div>
  )
}

/** The limit nearest its end, for the list. */
function tightest(limits: Limit[]): Limit | null {
  return limits.reduce<Limit | null>((most, l) => ((l.share ?? -1) > (most?.share ?? -1) ? l : most), null)
}

function Row({ agent, on, onPick }: { agent: AgentUsage; on: boolean; onPick: () => void }) {
  const { colors, scale } = useLook()
  const limit = tightest(agent.limits)
  return (
    <Button
      testId={`agent-${agent.id}`}
      aria-label={agent.name}
      aria-selected={on}
      onClick={onPick}
      style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10 * scale, borderRadius: radius.control, backgroundColor: on ? colors.surface2 : 'transparent', cursor: 'pointer', opacity: agent.used || on ? 1 : 0.7 }}
    >
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale }}>
        <BrandTile id={agent.id} name={agent.name} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text weight={600} oneLine>{agent.name}</Text>
          <Note>{agent.used ? agent.spent : 'Not used in this range'}</Note>
        </div>
      </div>
      {limit?.share != null && <Bar share={limit.share} height={4} />}
    </Button>
  )
}

function Limits({ agent }: { agent: AgentUsage }) {
  if (agent.limits.length === 0) return <Note>Session limits: none reported by this agent.</Note>
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 16 }}>
      {agent.limits.map((limit, at) => (
        <div key={at} testId={`limit-${agent.id}-${at}`} style={{ display: 'flex', flexDirection: 'column', gap: 6, flexGrow: 1, flexBasis: 220, minWidth: 0 }}>
          <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', gap: 8 }}>
            <Text weight={600}>{limit.name}</Text>
            {limit.share !== null && <Text second weight={600}>{`${Math.round(limit.share * 100)}%`}</Text>}
          </div>
          <Bar share={limit.share ?? 0} />
          <Note>{limit.state}</Note>
        </div>
      ))}
    </div>
  )
}

function Figures({ agent }: { agent: AgentUsage }) {
  const { scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
      {agent.figures.map(figure => (
        <div key={figure.label} style={{ display: 'flex', flexDirection: 'column', gap: 2, flexGrow: 1, flexBasis: 110 * scale, minWidth: 0 }}>
          <Note>{figure.label}</Note>
          <Text size="lg" weight={600} second oneLine>{figure.value}</Text>
        </div>
      ))}
    </div>
  )
}

function Models({ agent }: { agent: AgentUsage }) {
  const { colors, scale } = useLook()
  if (agent.models.length === 0) return null
  const figure = { color: colors.ink, fontFamily: SECONDARY, fontWeight: 500, fontSize: TYPE.label * scale, whiteSpace: 'nowrap' } as const
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <Text weight={600}>Models</Text>
      {agent.models.map(model => (
        <div key={model.name} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}><Text size="xs" oneLine>{model.name}</Text></div>
            <text style={figure}>{`${model.processed} · ${model.cost}`}</text>
          </div>
          <Bar share={model.share} height={3} warn={false} />
        </div>
      ))}
    </div>
  )
}

function Detail({ agent, onRefresh }: { agent: AgentUsage; onRefresh: () => Promise<void> }) {
  const { scale } = useLook()
  const [reading, setReading] = useState(false)
  const refresh = () => {
    setReading(true)
    void onRefresh().finally(() => setReading(false))
  }
  return (
    <div testId={`agent-detail-${agent.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 18, flexGrow: 1, flexBasis: 360, minWidth: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 * scale }}>
        <BrandTile id={agent.id} name={agent.name} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text size="base" weight={600}>{agent.name}</Text>
          <Note>
            {agent.signIn === 'none'
              ? 'Not signed in, as last reported.'
              : agent.liveProblem === null && agent.limits.length > 0
                ? 'Limits read live from its account'
                : agent.reported !== null ? `Last reported ${agent.reported}` : agent.unreported ?? ''}
          </Note>
        </div>
        <PressButton testId={`refresh-${agent.id}`} kind="quiet" onPress={refresh}>{reading ? 'Reading…' : 'Refresh'}</PressButton>
      </div>
      {agent.liveProblem !== null && <Text size="xs" tone="danger">{`Couldn't read live: ${agent.liveProblem} Showing what was last known.`}</Text>}
      <Limits agent={agent} />
      <Figures agent={agent} />
      <Models agent={agent} />
    </div>
  )
}

export function Agents({ agents, onRefresh }: { agents: AgentUsage[]; onRefresh: () => Promise<void> }) {
  const { colors } = useLook()
  const [picked, pick] = useState(agents[0]?.id ?? '')
  const agent = agents.find(a => a.id === picked) ?? agents[0]
  if (!agent) return null
  return (
    <Card>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 20 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, width: 240, flexShrink: 0 }}>
          {agents.map(a => <Row key={a.id} agent={a} on={a.id === agent.id} onPick={() => pick(a.id)} />)}
        </div>
        <div style={{ width: 1, flexShrink: 0, backgroundColor: colors.hairline }} />
        <Detail agent={agent} onRefresh={onRefresh} />
      </div>
    </Card>
  )
}
