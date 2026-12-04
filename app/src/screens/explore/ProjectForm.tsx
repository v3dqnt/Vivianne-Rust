// Writing a new project, or changing one.
import { useState } from 'react'
import type { ExplorePage, ProjectDraft } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Section } from '../../ui/page'
import { Text } from '../../ui/text'
import type { Shared } from './Explore'

type Form = NonNullable<ExplorePage['form']>

export function ProjectForm({ form, shared }: { form: Form; shared: Shared }) {
  const [draft, setDraft] = useState<ProjectDraft>({ name: form.name, summary: form.summary, description: form.description, guidance: form.guidance, tags: form.tags, category: form.category, joinPolicy: form.joinPolicy })
  const text = (key: 'name' | 'summary' | 'description' | 'guidance' | 'tags', label: string, rows?: number) => (
    <Field testId={`form-${key}`} label={label} placeholder={label} rows={rows} value={draft[key]} onChange={value => setDraft(now => ({ ...now, [key]: value }))} />
  )
  const policy = form.joinPolicies.find(one => one.policy === draft.joinPolicy)
  return (
    <Section title={form.editing ? 'Change the project' : 'New project'}>
      {text('name', 'Name')}
      {text('summary', 'In one line')}
      {text('description', 'Description', 4)}
      {text('guidance', 'How to take part', 3)}
      {text('tags', 'Tags, separated by commas')}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        <Choice testId="form-category" options={form.categories} value={draft.category} onPick={category => setDraft(now => ({ ...now, category }))} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        <Choice testId="policy" options={form.joinPolicies.map(one => ({ id: one.policy, label: one.label }))} value={draft.joinPolicy} onPick={joinPolicy => setDraft(now => ({ ...now, joinPolicy }))} />
      </div>
      {policy && <Text size="xs" tone="subtle">{policy.said}</Text>}
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        <PressButton testId="form-save" kind="primary" onPress={() => shared.run({ call: 'submit', draft })}>Save</PressButton>
        <PressButton testId="form-cancel" onPress={() => shared.run({ call: 'cancelForm' })}>Cancel</PressButton>
      </div>
    </Section>
  )
}
