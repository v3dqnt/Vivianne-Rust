// A project's pictures and videos on the overview, and its changelog on its own tab.
// Pictures come checked from the host (the service's storage, GitHub's avatars); links open in the person's browser.
import { useGpuix } from '@gpuix/react'
import { useState } from 'react'
import type { Showcase as Shown } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import type { Shared } from './Explore'
import { Gallery, Panel, Slot } from './Layout'

/** A picture file the person picks, or `null` when they cancel. */
export type PickMedia = (prompt: string) => Promise<string | null>

export function usePick(pick?: PickMedia): PickMedia {
  const { renderer } = useGpuix()
  return pick ?? (async prompt => (await renderer?.promptForPaths?.({ files: true, prompt }))?.[0] ?? null)
}

/** The screenshots, large with a strip to pick from, and for editors the slots to add more, the icon and a video. */
export function Media({ showcase, shared, pick }: { showcase: Shown; shared: Shared; pick?: PickMedia }) {
  const { run } = shared
  const choose = usePick(pick)
  const upload = async (kind: 'icon' | 'screenshot') => {
    const path = await choose(kind === 'icon' ? 'Use as the project icon' : 'Add a screenshot')
    if (path) run({ call: 'uploadMedia', kind, path })
  }
  const { screenshots, canEdit } = showcase
  const add = canEdit && showcase.roomForScreenshots ? <Slot testId="add-screenshot" label="Add screenshot" hint={screenshots.length ? undefined : 'png, jpg, webp or gif, up to 2 MB'} height={screenshots.length ? 60 : 200} width={screenshots.length ? 96 : undefined} onPress={() => void upload('screenshot')} /> : undefined
  return (
    <>
      {screenshots.length === 0 && add}
      {screenshots.length > 0 && <Gallery shots={screenshots} remove={canEdit ? id => run({ call: 'removeMedia', id }) : undefined} add={add} />}
      {canEdit && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          <PressButton testId="change-icon" kind="quiet" onPress={() => void upload('icon')}>{showcase.icon ? 'Change icon' : 'Add icon'}</PressButton>
          {showcase.icon && <PressButton testId="remove-icon" kind="quiet" onPress={() => run({ call: 'removeMedia', id: showcase.icon!.id })}>Remove icon</PressButton>}
          {showcase.videos.map(video => <PressButton key={video.id} testId={`remove-${video.id}`} kind="quiet" onPress={() => run({ call: 'removeMedia', id: video.id })}>{`Remove video: ${video.caption || video.site}`}</PressButton>)}
        </div>
      )}
      {canEdit && showcase.roomForVideos && <Keep testId="add-video" label="A video's address" placeholder="https://youtube.com/watch?v=…" action="Add video" onKeep={url => (url.trim() ? run({ call: 'addVideo', url: url.trim() }) : undefined)} />}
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
        <Panel label={editing ? 'Edit entry' : 'New entry'}>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
            <div style={{ width: 180 }}><Field testId="change-version" label="Version" placeholder="v1.2.0" value={version} onChange={setVersion} /></div>
            <div style={{ width: 160 }}><Field testId="change-day" label="Release date" placeholder="YYYY-MM-DD" value={day} onChange={setDay} /></div>
          </div>
          <Field testId="change-notes" label="What changed" placeholder="What changed in this release" rows={4} value={notes} onChange={setNotes} />
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId="change-save" kind="primary" onPress={save}>{editing ? 'Save entry' : 'Add entry'}</PressButton>
            {editing && <PressButton testId="change-cancel" kind="quiet" onPress={reset}>Cancel</PressButton>}
          </div>
        </Panel>
      )}
      {!showcase.changelog.length && (
        <Panel>
          <Text tone="subtle">{showcase.canEdit ? 'No entries yet. Write one above, or link a GitHub repository to show its releases.' : 'No changelog yet.'}</Text>
        </Panel>
      )}
      {showcase.changelog.map(entry => (
        <Panel key={entry.id ?? `gh-${entry.version}`}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 10 }}>
            <Text size="lg" weight={600}>{entry.version}</Text>
            {entry.title && entry.title !== entry.version && <Text tone="muted">{entry.title}</Text>}
            <div style={{ flexGrow: 1 }} />
            <Text size="label" tone="subtle">{entry.fromGithub ? `${entry.day} · from GitHub` : entry.day}</Text>
          </div>
          {entry.notes && <Text>{entry.notes}</Text>}
          {(entry.link || (showcase.canEdit && entry.id)) && (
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
          )}
        </Panel>
      ))}
    </>
  )
}
