// Source control: how commits and pull requests are written and reviewed, per project, the tools and Linear.
import { useState } from 'react'
import type { ModelPick, SourceControlSwitch } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, Switch, useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Picker } from '../Picker'
import { Tools } from './SourceTools'
import { Actions, Group } from '../Group'

const SWITCHES: [SourceControlSwitch, string][] = [
  ['removeAgentCredits', 'Remove agent credit lines when merging'],
  ['followTemplates', 'Follow the repository’s templates'],
  ['automaticReview', 'Review pull requests by itself'],
  ['reviewGuides', 'Offer an explanation of a change (beta)'],
  ['github', 'Let the agent use GitHub'],
]

export function SourceControlPage(props: PageProps) {
  const { api } = props
  const [project, setProject] = useState('')
  const of = useResource(() => api.sourceControl.page(project), project)
  const [picking, setPicking] = useState<'writer' | 'reviewer' | null>(null)
  const save = (work: () => unknown) => void of.run('Saving', work)
  const named = (pick: ModelPick | null) => (pick ? `${pick.provider}/${pick.model}` : 'The thread’s own')
  return (
    <>
      <Read of={of}>
        {page => (
          <>
            <Group title="Which project">
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
                <Choice testId="project" options={[{ id: '', label: 'All projects' }, ...page.projects.map(p => ({ id: p.key, label: p.name }))]} value={project} onPick={setProject} />
              </div>
              {project && page.overrides && (
                <Actions>
                  <PressButton testId="reset-project" kind="quiet" onPress={() => save(() => api.sourceControl.reset(project))}>Use the settings for all projects</PressButton>
                </Actions>
              )}
            </Group>
            <Group title="Commits and reviews">
              {SWITCHES.map(([which, label]) => (
                <Line key={which} label={label}>
                  <Switch testId={`sc-${which}`} label={label} on={page[which]} onChange={on => save(() => api.sourceControl.setSwitch(project, which, on))} />
                </Line>
              ))}
              <Line label="Writing style">
                <Choice testId="writing" options={[{ id: 'conventions', label: 'The repository’s conventions' }, { id: 'plain', label: 'Plain' }] as const} value={page.writing} onPick={writing => save(() => api.sourceControl.setWriting(project, writing))} />
              </Line>
              <Line label="Model that writes" hint={named(page.writer)}>
                <PressButton testId="writer" onPress={() => setPicking('writer')}>Choose</PressButton>
                {page.writer && <PressButton testId="writer-clear" kind="quiet" onPress={() => save(() => api.sourceControl.setWriter(project, null))}>Clear</PressButton>}
              </Line>
              <Line label="Model that reviews" hint={page.reviewer ? named(page.reviewer) : 'None chosen'}>
                <PressButton testId="reviewer" onPress={() => setPicking('reviewer')}>Choose</PressButton>
              </Line>
              <Line label="Findings go to">
                <Choice testId="review-thread" options={[{ id: 'author', label: 'The author’s thread' }, { id: 'new', label: 'A new thread' }] as const} value={page.reviewThread} onPick={thread => save(() => api.sourceControl.setReviewThread(project, thread))} />
              </Line>
            </Group>
            {picking && (
              <Picker
                title={picking === 'writer' ? 'Model that writes' : 'Model that reviews'}
                load={async () => (await api.sourceControl.models()).map(m => ({ value: `${m.provider}\n${m.model}`, label: `${m.provider}/${m.model}` }))}
                onClose={() => setPicking(null)}
                onPick={value => {
                  const [provider = '', model = ''] = value.split('\n')
                  setPicking(null)
                  save(() => (picking === 'writer' ? api.sourceControl.setWriter(project, { provider, model }) : api.sourceControl.setReviewer(project, { provider, model })))
                }}
              />
            )}
          </>
        )}
      </Read>
      <Tools {...props} />
    </>
  )
}
