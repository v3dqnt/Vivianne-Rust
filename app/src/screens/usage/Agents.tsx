// A card for each coding agent: what is left of its limits, and what it used in the range. Everything here is what
// the agent itself last said; opening the page starts none of them. Its account, email and plan are not shown.
import type { AgentUsage } from '../../bridge'
import { BrandTile } from '../../ui/brand'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card, Note, Side } from './parts'

function Line({ label, value }: { label: string; value: string }) {
  const { scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 12 * scale }}>
      <div style={{ display: 'flex', flexShrink: 0, width: 100 * scale }}>
        <Note>{label}</Note>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <Text oneLine>{value}</Text>
      </div>
    </div>
  )
}

function Limit({ testId, limit }: { testId: string; limit: AgentUsage['limits'][number] }) {
  const { colors } = useLook()
  const share = limit.share === null ? null : Math.min(1, Math.max(0, limit.share))
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <Text>{limit.name}</Text>
      {share !== null && (
        <div role="img" aria-label={`${Math.round(share * 100)}% used`} style={{ display: 'flex', height: 6, borderRadius: 3, backgroundColor: colors.recess }}>
          <div style={{ height: 6, width: `${share * 100}%`, borderRadius: 3, backgroundColor: share > 0.85 ? colors.danger : colors.accentText }} />
        </div>
      )}
      <Note>{limit.state}</Note>
    </div>
  )
}

function Agent({ agent }: { agent: AgentUsage }) {
  const { scale } = useLook()
  return (
    <Card testId={`agent-${agent.id}`} wide={340}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale }}>
        <BrandTile id={agent.id} name={agent.name} />
        <Text size="base" weight={600}>{agent.name}</Text>
      </div>
      {agent.unreported !== null && <Note>{agent.unreported}</Note>}
      {agent.signIn === 'none' && <Note>Not signed in, as last reported.</Note>}
      {agent.signIn !== 'none' && agent.reported !== null && <Line label="Reported" value={agent.reported} />}
      <Line label="In this range" value={agent.spent} />
      {agent.limits.length === 0 ? (
        <Note>Session limits: none reported by this agent.</Note>
      ) : (
        agent.limits.map((limit, at) => <Limit key={at} testId={`limit-${agent.id}-${at}`} limit={limit} />)
      )}
      <Note>Limit resets left: this agent does not report them to Vivianne.</Note>
    </Card>
  )
}

export function Agents({ agents }: { agents: AgentUsage[] }) {
  return (
    <Side>
      {agents.map(agent => <Agent key={agent.id} agent={agent} />)}
    </Side>
  )
}
