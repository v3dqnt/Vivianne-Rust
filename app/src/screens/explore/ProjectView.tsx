// One project's page: a cover in its colour with its icon and name, then what it is and its pictures on the left and
// how to take part, its facts and its contributors on the right. Requests, people, settings and activity are tabs.
import { ReviewPanel } from './Checks'
import { useState } from 'react'
import type { ProjectButton, ProjectPage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice, Keep } from '../../ui/controls'
import { Line, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { Shared } from './Explore'
import { Columns, Faces, Fact, Hero, Icon, Panel, Title } from './Layout'
import { Changelog, Media } from './Showcase'

/** What a draft holds and what can be done with it: change the text, look at it as it will be, throw it away, publish. */
function DraftBar({ draft, run }: { draft: NonNullable<ProjectPage['draft']>; run: Shared['run'] }) {
  const { colors } = useLook()
  const [sure, setSure] = useState(false)
  const said = draft.changes === 0 ? 'Editing. Changes are kept as a draft until you publish them.' : `${draft.changes} unpublished ${draft.changes === 1 ? 'change' : 'changes'}, only you can see ${draft.changes === 1 ? 'it' : 'them'}.`
  return (
    <div testId="draft-bar" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 0, paddingLeft: 16, paddingRight: 10, paddingTop: 8, paddingBottom: 8, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
      <div style={{ width: 8, height: 8, borderRadius: 4, flexShrink: 0, backgroundColor: colors.warning }} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <Text size="sm" weight={500}>{draft.editing ? 'Draft' : 'Previewing your draft'}</Text>
        <Text size="xs" tone="subtle">{draft.stale ? `${said} The live page changed since you started; publishing writes over its text.` : said}</Text>
      </div>
      {sure ? (
        <>
          <Text size="sm" tone="danger">{`Discard ${draft.changes === 1 ? 'this change' : `all ${draft.changes} changes`}?`}</Text>
          <PressButton testId="draft-discard-yes" kind="danger" onPress={() => {
            setSure(false)
            run({ call: 'discardDraft' })
          }}>Discard</PressButton>
          <PressButton testId="draft-discard-no" kind="quiet" onPress={() => setSure(false)}>Keep</PressButton>
        </>
      ) : (
        <>
          {draft.editing && <PressButton testId="project-edit" onPress={() => run({ call: 'editProject' })}>Edit text</PressButton>}
          <PressButton testId="draft-preview" kind="quiet" onPress={() => run({ call: draft.editing ? 'stopEditing' : 'startEditing' })}>{draft.editing ? 'Preview' : 'Keep editing'}</PressButton>
          {draft.changes > 0 && <PressButton testId="draft-discard" kind="quiet" onPress={() => setSure(true)}>Discard</PressButton>}
          {draft.changes > 0 && <PressButton testId="draft-publish" kind="primary" onPress={() => run({ call: 'publishDraft' })}>Publish changes</PressButton>}
          {draft.changes === 0 && <PressButton testId="draft-done" kind="primary" onPress={() => run({ call: 'stopEditing' })}>Done</PressButton>}
        </>
      )}
    </div>
  )
}

const textOf = (project: ProjectPage, title: string) => project.texts.find(text => text.title === title)?.text ?? ''

export function ProjectView({ project, shared }: { project: ProjectPage; shared: Shared }) {
  const { run, act, browse } = shared
  const [note, setNote] = useState('')
  const press = (button: ProjectButton, testId: string, kind: 'primary' | 'secondary' = 'secondary') => <PressButton testId={testId} kind={button.danger ? 'danger' : kind} onPress={() => act(button.action)}>{button.label}</PressButton>
  const { membership, people, showcase } = project
  const summary = textOf(project, 'Summary')
  const about = textOf(project, 'About')
  const guidance = textOf(project, 'How to contribute')
  const latest = showcase?.changelog[0]
  return (
    <>
      <Hero
        seed={project.id}
        back={<PressButton testId="project-back" kind="quiet" onPress={() => run({ call: 'back' })}>Back</PressButton>}
        icon={<Icon url={showcase?.icon?.url} name={project.name} seed={project.id} />}
        title={<Title>{project.name}</Title>}
        summary={summary ? <Text size="base" tone="muted">{summary}</Text> : null}
        chips={project.chips}
        actions={
          <>
            {project.canEdit && !project.draft && <PressButton testId="project-edit" onPress={() => run({ call: 'startEditing' })}>Edit page</PressButton>}
            {project.publish && press(project.publish.button, 'publish', 'primary')}
            {!project.publish && membership.button && press(membership.button, 'membership', 'primary')}
          </>
        }
      />
      {project.draft && <DraftBar draft={project.draft} run={run} />}
      <div style={{ display: 'flex', flexDirection: 'row', gap: 4, flexShrink: 0 }}>
        <Choice testId="section" value={project.section} onPick={section => run({ call: 'section', section })} options={project.tabs.map(tab => ({ id: tab.section, label: tab.label }))} />
      </div>
      {project.section === 'overview' && (
        <Columns
          main={
            <>
              {showcase && (showcase.screenshots.length > 0 || showcase.canEdit) && (
                <Panel label="Screenshots">
                  <Media showcase={showcase} shared={shared} />
                </Panel>
              )}
              {!showcase && !project.pagesOff && <Panel><Text tone="subtle">Reading…</Text></Panel>}
              {about && <Panel label="About"><Text>{about}</Text></Panel>}
              {guidance && <Panel label="How to contribute"><Text>{guidance}</Text></Panel>}
              {latest && (
                <Panel label="Latest release" action={<PressButton testId="all-changes" kind="quiet" onPress={() => run({ call: 'section', section: 'changelog' })}>All releases</PressButton>}>
                  <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 8 }}>
                    <Text weight={500}>{latest.version}</Text>
                    <Text size="label" tone="subtle">{latest.day}</Text>
                  </div>
                  {latest.notes && <Text size="sm" tone="muted">{latest.notes}</Text>}
                </Panel>
              )}
              {project.pagesOff && <Text testId="pages-off" size="xs" tone="subtle">This service doesn't keep screenshots, videos or a changelog yet.</Text>}
            </>
          }
          side={
            <>
              {project.review && <ReviewPanel review={project.review} />}
              <Panel label="Take part">
                <Text size="sm">{membership.loading ? 'Reading…' : membership.said}</Text>
                {project.publish && <Text size="sm" tone="muted">{project.publish.what}</Text>}
                {project.publish && membership.button && press(membership.button, 'membership')}
                {membership.join !== null && <Keep testId="join" width={150} label="A note to go with it" placeholder="A note (optional)" initial={note} action={membership.join} onKeep={text => {
                  setNote(text)
                  act({ do: 'join', note: text.trim() })
                }} />}
                {project.ownership && <Line label={project.ownership.what}>{press(project.ownership.button, 'ownership')}</Line>}
              </Panel>
              {(project.repository || project.linkHint || (showcase?.videos.length ?? 0) > 0) && (
                <Panel label="Links">
                  {project.repository && <Fact testId="repository" label="Repository" value={project.repository} onPress={() => browse(`https://github.com/${project.repository}`)} />}
                  {showcase?.videos.map(video => <Fact key={video.id} testId={`watch-${video.id}`} label="Video" value={video.caption || video.site} onPress={() => browse(video.url)} />)}
                  {project.linkHint && <Text size="xs" tone="subtle">A repository can be linked in Settings.</Text>}
                </Panel>
              )}
              {showcase && showcase.contributors.length > 0 && (
                <Panel label="Contributors">
                  <Faces people={showcase.contributors} open={browse} />
                </Panel>
              )}
            </>
          }
        />
      )}
      {project.section === 'changelog' && (showcase ? <Changelog showcase={showcase} shared={shared} /> : <Text tone="subtle">{project.pagesOff ? "This service doesn't keep a changelog yet." : 'Reading…'}</Text>)}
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
