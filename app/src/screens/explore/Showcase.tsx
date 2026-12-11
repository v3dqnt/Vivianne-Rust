// A project's showcase: its screenshots, videos and contributors on the overview, and its changelog on its own tab.
// Pictures come checked from the host (the service's storage, GitHub's avatars); links open in the person's browser.
import { useGpuix } from '@gpuix/react'
import { useState } from 'react'
import type { Showcase as Shown } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Line, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { Shared } from './Explore'

const SHOT_WIDTH = 288
const SHOT_HEIGHT = 180
const FACE = 28

/** A picture file the person picks, or `null` when they cancel. */
export type PickMedia = (prompt: string) => Promise<string | null>

export function usePick(pick?: PickMedia): PickMedia {
  const { renderer } = useGpuix()
  return pick ?? (async prompt => (await renderer?.promptForPaths?.({ files: true, prompt }))?.[0] ?? null)
}

/** The icon beside the project's name. */
export function ProjectIcon({ showcase, size = 40 }: { showcase: Shown | null; size?: number }) {
  if (!showcase?.icon) return null
  return <img testId="project-icon" src={showcase.icon.url} objectFit="cover" style={{ width: size, height: size, flexShrink: 0, borderRadius: radius.control }} />
}

export function Gallery({ showcase, shared, pick }: { showcase: Shown; shared: Shared; pick?: PickMedia }) {
  const { run, browse } = shared
  const { colors } = useLook()
  const choose = usePick(pick)
  const upload = async (kind: 'icon' | 'screenshot') => {
    const path = await choose(kind === 'icon' ? 'Use as the project icon' : 'Add a screenshot')
    if (path) run({ call: 'uploadMedia', kind, path })
  }
  const { screenshots, videos, contributors, canEdit } = showcase
  const empty = !screenshots.length && !videos.length
  return (
    <>
      {(!empty || canEdit) && (
        <Section title="Screenshots and videos" hint={canEdit ? 'Pictures are png, jpg, webp or gif, up to 2 MB.' : undefined}>
          {empty && <Text tone="subtle">Nothing here yet.</Text>}
          {screenshots.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 12 }}>
              {screenshots.map(shot => (
                <div key={shot.id} style={{ display: 'flex', flexDirection: 'column', gap: 6, width: SHOT_WIDTH }}>
                  <img testId={`shot-${shot.id}`} src={shot.url} objectFit="cover" style={{ width: SHOT_WIDTH, height: SHOT_HEIGHT, borderRadius: radius.control, backgroundColor: colors.recess }} />
                  <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
                    <div style={{ flexGrow: 1, minWidth: 0 }}>{shot.caption && <Text size="xs" tone="subtle">{shot.caption}</Text>}</div>
                    {canEdit && <PressButton testId={`remove-${shot.id}`} kind="quiet" onPress={() => run({ call: 'removeMedia', id: shot.id })}>Remove</PressButton>}
                  </div>
                </div>
              ))}
            </div>
          )}
          {videos.map(video => (
            <Line key={video.id} label={video.caption || `Video on ${video.site}`} hint={video.site}>
              <PressButton testId={`watch-${video.id}`} onPress={() => browse(video.url)}>Watch</PressButton>
              {canEdit && <PressButton testId={`remove-${video.id}`} kind="quiet" onPress={() => run({ call: 'removeMedia', id: video.id })}>Remove</PressButton>}
            </Line>
          ))}
          {canEdit && (
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
              <PressButton testId="change-icon" onPress={() => void upload('icon')}>{showcase.icon ? 'Change icon' : 'Add icon'}</PressButton>
              {showcase.roomForScreenshots && <PressButton testId="add-screenshot" onPress={() => void upload('screenshot')}>Add screenshot</PressButton>}
              {showcase.icon && <PressButton testId="remove-icon" kind="quiet" onPress={() => run({ call: 'removeMedia', id: showcase.icon!.id })}>Remove icon</PressButton>}
            </div>
          )}
          {canEdit && showcase.roomForVideos && <Keep testId="add-video" width={420} label="A video's address" placeholder="https://youtube.com/watch?v=…" action="Add video" onKeep={url => (url.trim() ? run({ call: 'addVideo', url: url.trim() }) : undefined)} />}
        </Section>
      )}
      {contributors.length > 0 && (
        <Section title="Contributors" hint="From the linked repository on GitHub">
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
            {contributors.map(person => (
              <div key={person.login} testId={`contributor-${person.login}`} onClick={() => browse(person.profile)} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingTop: 4, paddingBottom: 4, paddingLeft: 4, paddingRight: 10, borderRadius: FACE, backgroundColor: colors.surface2, cursor: 'pointer' }}>
                {person.avatar ? <img src={person.avatar} objectFit="cover" style={{ width: FACE, height: FACE, borderRadius: FACE / 2 }} /> : <div style={{ width: FACE, height: FACE, borderRadius: FACE / 2, backgroundColor: colors.recess }} />}
                <Text size="sm">{person.login}</Text>
                <Text size="xs" tone="subtle">{`${person.commits} ${person.commits === 1 ? 'commit' : 'commits'}`}</Text>
              </div>
            ))}
          </div>
        </Section>
      )}
    </>
  )
}

const today = () => new Date().toISOString().slice(0, 10)

export function Changelog({ showcase, shared }: { showcase: Shown; shared: Shared }) {
  const { run, browse } = shared
  const [editing, setEditing] = useState<string | null>(null)
  const [version, setVersion] = useState('')
  const [day, setDay] = useState(today)
  const [notes, setNotes] = useState('')
  const reset = () => {
    setEditing(null)
    setVersion('')
    setDay(today())
    setNotes('')
  }
  const save = () => {
    if (!version.trim()) return
    run({ call: 'writeChange', ...(editing ? { id: editing } : {}), version: version.trim(), releasedOn: day.trim(), notes })
    reset()
  }
  return (
    <>
      {showcase.canEdit && (
        <Section title={editing ? 'Edit entry' : 'New entry'}>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
            <div style={{ width: 180 }}><Field testId="change-version" label="Version" placeholder="v1.2.0" value={version} onChange={setVersion} /></div>
            <div style={{ width: 160 }}><Field testId="change-day" label="Release date" placeholder="YYYY-MM-DD" value={day} onChange={setDay} /></div>
          </div>
          <Field testId="change-notes" label="What changed" placeholder="What changed in this release" rows={4} value={notes} onChange={setNotes} />
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId="change-save" kind="primary" onPress={save}>{editing ? 'Save entry' : 'Add entry'}</PressButton>
            {editing && <PressButton testId="change-cancel" kind="quiet" onPress={reset}>Cancel</PressButton>}
          </div>
        </Section>
      )}
      {!showcase.changelog.length && (
        <Section>
          <Text tone="subtle">{showcase.canEdit ? 'No entries yet. Write one above, or link a GitHub repository to show its releases.' : 'No changelog yet.'}</Text>
        </Section>
      )}
      {showcase.changelog.map(entry => (
        <Section key={entry.id ?? `gh-${entry.version}`} title={entry.title && entry.title !== entry.version ? `${entry.version} · ${entry.title}` : entry.version} hint={entry.fromGithub ? `${entry.day} · Release on GitHub` : entry.day}>
          {entry.notes && <Text>{entry.notes}</Text>}
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            {entry.link && <PressButton testId={`release-${entry.version}`} kind="quiet" onPress={() => browse(entry.link!)}>Open on GitHub</PressButton>}
            {showcase.canEdit && entry.id && (
              <>
                <PressButton testId={`edit-${entry.id}`} kind="quiet" onPress={() => {
                  setEditing(entry.id)
                  setVersion(entry.version)
                  setDay(entry.day)
                  setNotes(entry.notes)
                }}>Edit</PressButton>
                <PressButton testId={`delete-${entry.id}`} kind="quiet" onPress={() => run({ call: 'removeChange', id: entry.id! })}>Remove</PressButton>
              </>
            )}
          </div>
        </Section>
      ))}
    </>
  )
}
