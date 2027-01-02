// Source control: how commits and pull requests are written and reviewed, per project, the tools and Linear.
import { useState } from 'react'
import type { ModelPick, SourceControlSwitch } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, Switch } from '../../../ui/controls'
import type { IconName } from '../../../ui/icon'
import { Dropdown } from '../../../ui/dropdown'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Item, Lists, Section, TINT } from '../List'
import { Picker } from '../Picker'
import { GithubAccount } from './GithubAccount'
import { Tools } from './SourceTools'

/** How messages are worded, and where review findings go: fixed choices, so kept here and not built on each draw. */
const WRITING = [{ id: 'conventions', label: 'Repository’s' }, { id: 'plain', label: 'Plain' }] as const
const REVIEW_THREAD = [{ id: 'author', label: 'Author’s thread' }, { id: 'new', label: 'New thread' }] as const

const SWITCHES: [SourceControlSwitch, string, string, IconName, string][] = [
  ['removeAgentCredits', 'Drop agent credit lines', 'Strip them from merged commits', 'close', TINT.red],
  ['followTemplates', 'Follow repository templates', 'Fill in its own templates', 'page', TINT.blue],
  ['automaticReview', 'Review pull requests itself', 'Without being asked', 'reviews', TINT.indigo],
  ['reviewGuides', 'Explain changes (beta)', 'Offer a walkthrough of what changed', 'bookOpen', TINT.teal],
  ['github', 'Use GitHub', 'Work with issues and pull requests', 'github', TINT.grey],
]

export function SourceControlPage(props: PageProps) {
  const { api } = props
  const [project, setProject] = useState('')
  const of = useResource(() => api.sourceControl.page(project), project)
  const [picking, setPicking] = useState<'writer' | 'reviewer' | null>(null)
  const save = (work: () => unknown) => void of.run('Saving', work)
  const named = (pick: ModelPick | null) => (pick ? `${pick.provider}/${pick.model}` : 'The thread’s own')
  return (
    <Lists>
      <Read of={of}>
        {page => (
          <Lists>
            <Section title="Project">
              <Item icon="home" color={TINT.blue} title="Applies to" detail={project && page.overrides ? 'This project has its own settings' : 'Settings can differ per project'} end={
                <>
                  {project && page.overrides && (
                    <PressButton testId="reset-project" kind="quiet" onPress={() => save(() => api.sourceControl.reset(project))}>Use the shared settings</PressButton>
                  )}
                  <Dropdown testId="project" label="Project" options={[{ id: '', label: 'All projects' }, ...page.projects.map(p => ({ id: p.key, label: p.name }))]} value={project} onPick={setProject} />
                </>
              } />
            </Section>
            <Section title="Commits and reviews">
              {SWITCHES.map(([which, label, hint, icon, color]) => (
                <Item key={which} icon={icon} color={color} title={label} detail={hint} end={
                  <Switch testId={`sc-${which}`} label={label} on={page[which]} onChange={on => save(() => api.sourceControl.setSwitch(project, which, on))} />
                } />
              ))}
              <Item icon="pencil" color={TINT.orange} title="Writing style" detail="How messages are worded" end={
                <Choice testId="writing" options={WRITING} value={page.writing} onPick={writing => save(() => api.sourceControl.setWriting(project, writing))} />
              } />
            </Section>
            <Section title="Models">
              <Item icon="bot" color={TINT.indigo} title="Writes" detail={named(page.writer)} end={
                <>
                  {page.writer && <PressButton testId="writer-clear" kind="quiet" onPress={() => save(() => api.sourceControl.setWriter(project, null))}>Clear</PressButton>}
                  <PressButton testId="writer" onPress={() => setPicking('writer')}>Choose</PressButton>
                </>
              } />
              <Item icon="eye" color={TINT.teal} title="Reviews" detail={page.reviewer ? named(page.reviewer) : 'None chosen'} end={
                <PressButton testId="reviewer" onPress={() => setPicking('reviewer')}>Choose</PressButton>
              } />
              <Item icon="inbox" color={TINT.pink} title="Findings go to" detail="Where review comments are sent" end={
                <Choice testId="review-thread" options={REVIEW_THREAD} value={page.reviewThread} onPick={thread => save(() => api.sourceControl.setReviewThread(project, thread))} />
              } />
            </Section>
            {picking && (
              <Picker
                title={picking === 'writer' ? 'Model that writes' : 'Model that reviews'}
                load={async () => (await api.sourceControl.models()).map(m => ({ provider: m.provider, id: m.model, name: m.model }))}
                onClose={() => setPicking(null)}
                onPick={(provider, model) => {
                  setPicking(null)
                  save(() => (picking === 'writer' ? api.sourceControl.setWriter(project, { provider, model }) : api.sourceControl.setReviewer(project, { provider, model })))
                }}
              />
            )}
          </Lists>
        )}
      </Read>
      <GithubAccount api={api} />
      <Tools {...props} />
    </Lists>
  )
}
