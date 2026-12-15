// Advisor and council: one model the agent may ask, or a panel that reviews finished work. A council takes the place
// of the advisor when both are set. Any model with a key can be either, picked with the app's model picker. Kept in
// settings.json, never in a repository.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'
import { Picker } from '../Picker'

export function AdvisorsPage({ api }: PageProps) {
  const of = useResource(() => api.providers.advisors())
  const [picking, setPicking] = useState<'advisor' | 'council' | null>(null)
  const load = async () => (await api.providers.routingModels()).map(one => {
    const [provider = '', ...id] = one.value.split('/')
    return { provider, id: id.join('/'), name: one.label.replace(' (' + provider + ')', '') }
  })
  return (
    <Read of={of}>
      {page => {
        const seated = new Set(page.members.map(member => `${member.kind}:${member.value}`))
        const free = page.agents.filter(agent => agent.ready && !seated.has(`acp:${agent.id}`))
        const suggested = page.advisors.filter(row => row.keyed).map(row => row.label)
        return (
          <>
            <Group title="Advisor" hint="A model the agent may ask while it works, for a second view on a plan. It sees the same conversation.">
              <Line label={page.advisor?.replace(/^harness\//, '') ?? 'None'} hint={page.advisor ? (page.advisor.startsWith('harness/') ? 'Coding agent, read-only' : 'Model') : 'No advisor'}>
                {page.advisor && <PressButton testId="advisor-clear" kind="quiet" onPress={() => void of.run('Saving', () => api.providers.setAdvisor(null))}>Clear</PressButton>}
                <PressButton testId="advisor-choose" onPress={() => setPicking('advisor')}>Choose</PressButton>
              </Line>
              {suggested.length > 0 && <Text size="xs" tone="subtle">{`Suggested: ${suggested.join(', ')}. Any model you have a key for works, or a coding agent.`}</Text>}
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
                  <Line label="Add a model">
                    <PressButton testId="council-model" onPress={() => setPicking('council')}>Choose</PressButton>
                  </Line>
                  {free.length > 0 && <Text size="xs" tone="subtle">Or a coding agent that is set up:</Text>}
                  {free.map(agent => (
                    <Line key={agent.id} label={agent.name}>
                      <PressButton testId={`council-add-${agent.id}`} kind="quiet" onPress={() => void of.run('Saving', () => api.providers.addCouncilMember('acp', agent.id))}>Add</PressButton>
                    </Line>
                  ))}
                </>
              )}
            </Group>
            {picking && (
              <Picker
                title={picking === 'advisor' ? 'Advisor model' : 'Council member'}
                load={load}
                onClose={() => setPicking(null)}
                onPick={(provider, id) => {
                  const which = picking
                  setPicking(null)
                  const value = provider + '/' + id
                  // A coding agent sits on the council as itself; as the advisor it is saved under its provider.
                  void of.run('Saving', () => (which === 'advisor' ? api.providers.setAdvisor(value) : provider === 'harness' ? api.providers.addCouncilMember('acp', id) : api.providers.addCouncilMember('api', value)))
                }}
              />
            )}
          </>
        )
      }}
    </Read>
  )
}
