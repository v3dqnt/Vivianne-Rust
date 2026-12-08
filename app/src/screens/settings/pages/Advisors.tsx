// Advisor and council: one bigger model the agent may ask, or a panel that reviews finished work. A council takes the
// place of the advisor when both are set. Kept in settings.json, never in a repository.
import { PressButton } from '../../../ui/button'
import { Choice, Keep } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'

export function AdvisorsPage({ api }: PageProps) {
  const of = useResource(() => api.providers.advisors())
  return (
    <Read of={of}>
      {page => {
        const keyed = page.advisors.filter(row => row.keyed)
        const unkeyed = page.advisors.filter(row => !row.keyed)
        const seated = new Set(page.members.map(member => `${member.kind}:${member.value}`))
        const free = page.agents.filter(agent => agent.ready && !seated.has(`acp:${agent.id}`))
        return (
          <>
            <Group title="Advisor" hint="A stronger model the agent may ask while it works, for a second view on a plan. It sees the same conversation.">
              {keyed.length === 0 ? (
                <Text tone="muted">An advisor needs a key for one of these providers. Add one under Providers.</Text>
              ) : (
                <Choice testId="advisor" value={page.advisor ?? ''} options={[{ id: '', label: 'None' }, ...keyed.map(row => ({ id: row.value, label: row.label }))]} onPick={value => void of.run('Saving', () => api.providers.setAdvisor(value || null))} />
              )}
              {keyed.length > 0 && unkeyed.length > 0 && <Text size="xs" tone="subtle">{`Also available with a key: ${unkeyed.map(row => row.label).join(', ')}.`}</Text>}
            </Group>
            <Group title="Council" hint={`${page.min} to ${page.max} different agents each review the same finished work on their own. A council replaces the advisor.`}>
              {page.members.length === 0 && <Text tone="muted">No council. Add at least three members.</Text>}
              {page.members.map(member => (
                <Line key={`${member.kind}:${member.value}`} label={member.name} hint={member.kind === 'acp' ? 'Coding agent' : 'Model'}>
                  <PressButton testId={`council-remove-${member.kind}-${member.value}`} kind="quiet" onPress={() => void of.run('Saving', () => api.providers.removeCouncilMember(member.kind, member.value))}>Remove</PressButton>
                </Line>
              ))}
              {page.problem && <Text tone="muted">{`Not in use yet: ${page.problem}.`}</Text>}
              {page.members.length < page.max && (
                <>
                  <Keep testId="council-model" label="Add a model" width={320} placeholder="provider/model-id" action="Add" onKeep={text => of.run('Saving', () => api.providers.addCouncilMember('api', text.trim()))} />
                  {free.length > 0 && <Text size="xs" tone="subtle">Or a coding agent that is set up:</Text>}
                  {free.map(agent => (
                    <Line key={agent.id} label={agent.name}>
                      <PressButton testId={`council-add-${agent.id}`} kind="quiet" onPress={() => void of.run('Saving', () => api.providers.addCouncilMember('acp', agent.id))}>Add</PressButton>
                    </Line>
                  ))}
                </>
              )}
            </Group>
          </>
        )
      }}
    </Read>
  )
}
