// One project: what it is, who asked to join, who is in it, its settings and what happened.
import { useState } from 'react'
import type { ProjectButton, ProjectPage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice, Keep } from '../../ui/controls'
import { Line, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import type { Shared } from './Explore'
import { Changelog, Gallery, ProjectIcon } from './Showcase'

export function ProjectView({ project, shared }: { project: ProjectPage; shared: Shared }) {
  const { run, act } = shared
  const [note, setNote] = useState('')
  const press = (button: ProjectButton, testId: string) => <PressButton testId={testId} kind={button.danger ? 'danger' : 'secondary'} onPress={() => act(button.action)}>{button.label}</PressButton>
  const { membership, people } = project
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 0 }}>
        <PressButton testId="project-back" kind="quiet" onPress={() => run({ call: 'back' })}>Back</PressButton>
        <ProjectIcon showcase={project.showcase} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text testId="project-name" size="base" weight={500}>{project.name}</Text>
          <Text size="xs" tone="subtle">{project.chips.map(chip => chip.text).join(' · ')}</Text>
        </div>
        {project.canEdit && <PressButton testId="project-edit" onPress={() => run({ call: 'editProject' })}>Edit</PressButton>}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 4, flexShrink: 0 }}>
        <Choice testId="section" value={project.section} onPick={section => run({ call: 'section', section })} options={project.tabs.map(tab => ({ id: tab.section, label: tab.label }))} />
      </div>
      {project.section === 'overview' && (
        <>
          <Section>
            <Line label={membership.loading ? 'Reading…' : membership.said}>{membership.button && press(membership.button, 'membership')}</Line>
            {membership.join !== null && <Keep testId="join" width={360} label="A note to go with it" placeholder="A note (optional)" initial={note} action={membership.join} onKeep={text => {
              setNote(text)
              act({ do: 'join', note: text.trim() })
            }} />}
            {project.publish && <Line label={project.publish.what}>{press(project.publish.button, 'publish')}</Line>}
            {project.ownership && <Line label={project.ownership.what}>{press(project.ownership.button, 'ownership')}</Line>}
            {project.repository && <Line label="Repository" hint={project.repository} />}
            {project.linkHint && <Text size="xs" tone="subtle">A repository can be linked in Settings.</Text>}
          </Section>
          {project.texts.map(text => (
            <Section key={text.title} title={text.title}>
              <Text>{text.text}</Text>
            </Section>
          ))}
          {project.showcase && <Gallery showcase={project.showcase} shared={shared} />}
          {project.pagesOff && <Text testId="pages-off" size="xs" tone="subtle">This service doesn't keep screenshots, videos or a changelog yet.</Text>}
        </>
      )}
      {project.section === 'changelog' && (project.showcase ? <Changelog showcase={project.showcase} shared={shared} /> : <Text tone="subtle">{project.pagesOff ? "This service doesn't keep a changelog yet." : 'Reading…'}</Text>)}
      {project.section === 'requests' && (
        <Section title="Requests">
          {!project.requests?.length && <Text tone="subtle">Nobody is waiting.</Text>}
          {project.requests?.map((request, at) => (
            <Line key={at} label={request.who} hint={request.note}>
              {press(request.approve, `approve-${at}`)}
              {press(request.decline, `decline-${at}`)}
            </Line>
          ))}
        </Section>
      )}
      {project.section === 'people' && people && (
        <Section title="People">
          {people.members.map(member => (
            <Line key={member.user} label={member.who} hint={member.chips.map(chip => chip.text).join(' · ')}>
              {member.menu.map((button, at) => <PressButton key={button.label} testId={`member-${member.user}-${at}`} kind="quiet" onPress={() => act(button.action)}>{button.label}</PressButton>)}
            </Line>
          ))}
          {people.leftOut > 0 && <Text size="xs" tone="subtle">{`and ${people.leftOut} more`}</Text>}
          {people.canInvite && <Keep testId="invite" label="Invite by user id" placeholder="User id" action="Invite" onKeep={user => (user.trim() ? act({ do: 'invite', user: user.trim() }) : undefined)} />}
        </Section>
      )}
      {project.section === 'settings' && (
        <Section title="Settings">
          {project.canLink && <Keep testId="link" width={360} label="Repository" placeholder="owner/name" initial={project.repository ?? ''} action="Link" onKeep={text => (text.trim() ? act({ do: 'linkRepository', text: text.trim() }) : undefined)} />}
          {project.canLink && project.repository && <Line label="Linked repository"><PressButton testId="unlink" onPress={() => act({ do: 'unlinkRepository' })}>Unlink</PressButton></Line>}
          {project.settings.map((setting, at) => <Line key={at} label={setting.what}>{press(setting.button, `setting-${at}`)}</Line>)}
        </Section>
      )}
      {project.section === 'activity' && (
        <Section title="Activity">
          {!project.activity?.length && <Text tone="subtle">Nothing yet.</Text>}
          {project.activity?.map((entry, at) => <Line key={at} label={entry.what} hint={`${entry.by} · ${entry.at}`} />)}
        </Section>
      )}
    </>
  )
}
