// Writing a new project, or changing one, on the page it will become: the same cover, icon, columns and panels as the
// published page, with a field or an empty slot wherever something will go.
import { FolderChecks } from './Checks'
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { ExplorePage, ProjectChip, ProjectDraft } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import type { Shared } from './Explore'
import { Columns, Gallery, Hero, Icon, Panel, Slot } from './Layout'
import { usePick, type PickMedia } from './Showcase'

type Form = NonNullable<ExplorePage['form']>

const MOST_SHOTS = 12
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

export function ProjectForm({ form, shared, pick }: { form: Form; shared: Shared; pick?: PickMedia }) {
  const choose = usePick(pick)
  const [icon, setIcon] = useState<string | null>(null)
  const [shots, setShots] = useState<string[]>([])
  const [draft, setDraft] = useState<ProjectDraft>({ name: form.name, summary: form.summary, description: form.description, guidance: form.guidance, tags: form.tags, category: form.category, joinPolicy: form.joinPolicy })
  const set = (key: 'name' | 'summary' | 'description' | 'guidance' | 'tags') => (value: string) => setDraft(now => ({ ...now, [key]: value }))
  const policy = form.joinPolicies.find(one => one.policy === draft.joinPolicy)
  const chips: ProjectChip[] = [draft.category, ...draft.tags.split(',')].map(text => text.trim()).filter(Boolean).map(text => ({ text, warning: false }))
  const seed = draft.name || 'new project'
  const addShot = () => void choose('Add a screenshot').then(path => path && setShots(now => (now.includes(path) ? now : [...now, path])))
  const pickIcon = () => void choose('Use as the project icon').then(path => path && setIcon(path))
  const save = () => shared.run({ call: 'submit', draft: { ...draft, icon, screenshots: shots } })
  return (
    <>
      <Hero
        seed={seed}
        back={<PressButton testId="form-cancel" kind="quiet" onPress={() => shared.run({ call: 'cancelForm' })}>Cancel</PressButton>}
        icon={icon ? (
          <Button testId="form-icon" aria-label="Change the icon" onClick={pickIcon} style={{ display: 'flex', cursor: 'pointer' }}><Icon url={icon} name={draft.name} seed={seed} /></Button>
        ) : (
          <Slot testId="form-icon" label="Icon" width={76} height={76} onPress={pickIcon} />
        )}
        title={<Field testId="form-name" label="Name" placeholder="Name" size={24} weight={600} value={draft.name} onChange={set('name')} />}
        summary={<Field testId="form-summary" label="In one line" placeholder="What it is, in one line" size={15} value={draft.summary} onChange={set('summary')} />}
        chips={chips}
        actions={
          <>
            {icon && <PressButton testId="form-icon-clear" kind="quiet" onPress={() => setIcon(null)}>Remove icon</PressButton>}
            <PressButton testId="form-save" kind="primary" onPress={save}>{form.editing ? 'Save changes' : 'Create project'}</PressButton>
          </>
        }
      />
      <Columns
        main={
          <>
            <Panel label="Screenshots" action={<Text size="label" tone="subtle">{`${shots.length} of ${MOST_SHOTS}`}</Text>}>
              {shots.length === 0 ? (
                <Slot testId="form-shot" label="Add screenshot" hint="png, jpg, webp or gif, up to 2 MB" height={200} onPress={addShot} />
              ) : (
                <Gallery
                  shots={shots.map(path => ({ id: fileName(path), url: path, caption: fileName(path) }))}
                  remove={id => setShots(now => now.filter(path => fileName(path) !== id))}
                  add={shots.length < MOST_SHOTS ? <Slot testId="form-shot" label="Add" width={96} height={60} onPress={addShot} /> : undefined}
                />
              )}
            </Panel>
            <Panel label="About">
              <Field testId="form-description" label="Description" placeholder="What it does, who it's for, how it's built" rows={5} value={draft.description} onChange={set('description')} />
            </Panel>
            <Panel label="How to contribute">
              <Field testId="form-guidance" label="How to take part" placeholder="Where to start, what help is wanted" rows={3} value={draft.guidance} onChange={set('guidance')} />
            </Panel>
          </>
        }
        side={
          <>
            {form.local && <FolderChecks local={form.local} />}
            <Panel label="Take part">
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
                <Choice testId="policy" options={form.joinPolicies.map(one => ({ id: one.policy, label: one.label }))} value={draft.joinPolicy} onPick={joinPolicy => setDraft(now => ({ ...now, joinPolicy }))} />
              </div>
              {policy && <Text size="xs" tone="subtle">{policy.said}</Text>}
            </Panel>
            <Panel label="Category">
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
                <Choice testId="form-category" options={form.categories} value={draft.category} onPick={category => setDraft(now => ({ ...now, category }))} />
              </div>
            </Panel>
            <Panel label="Tags">
              <Field testId="form-tags" label="Tags, separated by commas" placeholder="rust, agents, cli" value={draft.tags} onChange={set('tags')} />
            </Panel>
            <Text size="xs" tone="subtle">Pictures are added once the project is saved.</Text>
          </>
        }
      />
    </>
  )
}
