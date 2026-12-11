// Writing a new project, or changing one.
import { useState } from 'react'
import type { ExplorePage, ProjectDraft } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Section } from '../../ui/page'
import { Text } from '../../ui/text'
import { usePick, type PickMedia } from './Showcase'
import type { Shared } from './Explore'

type Form = NonNullable<ExplorePage['form']>

export function ProjectForm({ form, shared, pick }: { form: Form; shared: Shared; pick?: PickMedia }) {
  const choose = usePick(pick)
  const [icon, setIcon] = useState<string | null>(null)
  const [shots, setShots] = useState<string[]>([])
  const name = (path: string) => path.split(/[\/]/).pop() ?? path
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
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
        <Text size="sm" weight={500}>Pictures</Text>
        <Text size="xs" tone="subtle">An icon and up to 12 screenshots: png, jpg, webp or gif, up to 2 MB each. They're added once the project is saved.</Text>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          <PressButton testId="form-icon" onPress={() => void choose('Use as the project icon').then(path => path && setIcon(path))}>{icon ? 'Change icon' : 'Add icon'}</PressButton>
          {icon && <Text size="xs" tone="subtle">{name(icon)}</Text>}
          {icon && <PressButton testId="form-icon-clear" kind="quiet" onPress={() => setIcon(null)}>Remove</PressButton>}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          {shots.length < 12 && <PressButton testId="form-shot" onPress={() => void choose('Add a screenshot').then(path => path && setShots(now => (now.includes(path) ? now : [...now, path])))}>Add screenshot</PressButton>}
          {shots.map(path => <PressButton key={path} testId={`form-shot-${name(path)}`} kind="quiet" label={`Remove ${name(path)}`} onPress={() => setShots(now => now.filter(one => one !== path))}>{`${name(path)} ×`}</PressButton>)}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        <PressButton testId="form-save" kind="primary" onPress={() => shared.run({ call: 'submit', draft: { ...draft, icon, screenshots: shots } })}>Save</PressButton>
        <PressButton testId="form-cancel" onPress={() => shared.run({ call: 'cancelForm' })}>Cancel</PressButton>
      </div>
    </Section>
  )
}
