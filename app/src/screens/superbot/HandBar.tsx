// Under the message box: where handed-over work is done, in which project and thread, and with which model and how much
// thinking. Each starts on the bot's own choice, and picking one narrows the ones after it to what fits.
import { useState } from 'react'
import type { Hand, HandModel, SuperbotPage } from '../../bridge'
import { Floating, useOpener } from '../../ui/floating'
import type { IconName } from '../../ui/icon'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { ModelPanel, type Seat } from '../../ui/modelPanel'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'

type Choices = Pick<SuperbotPage, 'places' | 'projects' | 'models'>

const levelled = (level: string) => level.slice(0, 1).toUpperCase() + level.slice(1)
const modelOf = (models: HandModel[], hand: Hand) => models.find(one => one.seat === hand.model?.seat && one.id === hand.model.id)

/** What can still be picked with what is picked already. */
export function offered({ places, projects, models }: Choices, hand: Hand): Choices {
  const at = (places_: string[]) => !hand.place || places_.includes(hand.place)
  return { places, projects: projects.filter(one => at(one.places)), models: models.filter(one => at(one.places)) }
}

/** The hand with what no longer fits taken out: a project the new place does not have, a level the new model lacks. */
export function fitted(all: Choices, hand: Hand): Hand {
  const { projects, models } = offered(all, hand)
  const project = projects.find(one => one.id === hand.project)
  const model = modelOf(models, hand)
  return {
    ...(hand.place ? { place: hand.place } : {}),
    ...(project ? { project: project.id } : {}),
    ...(project?.threads.some(one => one.id === hand.thread) ? { thread: hand.thread } : {}),
    ...(model ? { model: hand.model } : {}),
    ...(model && hand.thinking && model.thinking.includes(hand.thinking) ? { thinking: hand.thinking } : {}),
  }
}

function seats(models: HandModel[]): Seat[] {
  const made = new Map<string, Seat>()
  for (const { seat, seatName, id, name } of models) {
    const one = made.get(seat) ?? { id: seat, name: seatName, kind: 'api' as const, models: [] }
    one.models.push({ id, name })
    made.set(seat, one)
  }
  return [...made.values()]
}

export function HandBar({ page, hand, onChange }: { page: Choices; hand: Hand; onChange: (hand: Hand) => void }) {
  const { places, projects, models } = offered(page, hand)
  const put = (next: Hand) => onChange(fitted(page, { ...hand, ...next }))
  const place = places.find(one => one.id === hand.place)
  const project = projects.find(one => one.id === hand.project)
  const thread = project?.threads.find(one => one.id === hand.thread)
  const placeIcon: IconName = place?.kind === 'cloud' ? 'cloud' : 'monitor'
  return (
    <div testId="hand" role="group" aria-label="How work is handed over" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 2, minWidth: 0, paddingLeft: 6 }}>
      <div style={{ display: 'flex', flexShrink: 0, paddingRight: 4 }}><Text size="xs" tone="subtle">Work it hands over</Text></div>
      <Pick
        id="place"
        icon={placeIcon}
        label={place?.name ?? 'Runs anywhere'}
        tip="Where the work is done"
        auto="Superbot picks the best one"
        value={hand.place}
        options={places.filter(one => !one.why).map(one => ({ id: one.id, label: one.name }))}
        notes={places.filter(one => one.why).map(one => `${one.name}: ${one.why}`)}
        onPick={next => put({ place: next })}
      />
      <Pick
        id="project"
        icon="folderOpen"
        label={project?.name ?? 'Any project'}
        tip="The project it belongs to"
        auto="Superbot works it out"
        value={hand.project}
        options={projects.map(one => ({ id: one.id, label: one.name }))}
        notes={projects.length ? [] : ['No projects there yet']}
        onPick={next => put({ project: next, thread: undefined })}
      />
      {project && project.threads.length > 0 && (
        <Pick
          id="thread"
          icon="chatBubble"
          label={thread?.title ?? 'Any thread'}
          tip="Go on in a thread, or start a new one"
          auto="Superbot picks one or starts a new one"
          value={hand.thread}
          options={project.threads.map(one => ({ id: one.id, label: one.title }))}
          notes={[]}
          onPick={next => put({ thread: next })}
        />
      )}
      <ModelPick models={models} hand={hand} onPick={put} />
    </div>
  )
}

function Pick({ id, icon, label, tip, auto, value, options, notes, onPick }: {
  id: string
  icon: IconName
  label: string
  tip: string
  /** What the first choice says: the bot's own. */
  auto: string
  value: string | undefined
  options: { id: string; label: string }[]
  /** Said under the choices, with nothing to press: what cannot be picked, and why. */
  notes: string[]
  onPick: (id: string | undefined) => void
}) {
  const entries: MenuEntry[] = [
    { id: `${id}-auto`, label: auto, checked: value === undefined, onPress: () => onPick(undefined) },
    'separator',
    ...options.map(one => ({ id: `${id}-${one.id}`, label: one.label, checked: one.id === value, onPress: () => onPick(one.id) })),
    ...notes.map(heading => ({ heading })),
  ]
  return <Menu shrink side="top" entries={entries} trigger={(press, open) => <MenuButton testId={`hand-${id}`} icon={icon} label={label} tip={tip} open={open} press={press} />} />
}

function ModelPick({ models, hand, onPick }: { models: HandModel[]; hand: Hand; onPick: (hand: Hand) => void }) {
  const [open, setOpen] = useState(false)
  const opener = useOpener(open, setOpen)
  const model = modelOf(models, hand)
  const label = model ? [model.name, hand.thinking && `${levelled(hand.thinking)} thinking`].filter(Boolean).join(', ') : 'Best model'
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'start', justifyContent: 'center', minWidth: 0, flexShrink: 1 }}>
      <MenuButton testId="hand-model" icon="bot" label={label} tip="The model that does the work, and how much it thinks" open={open} press={opener.press} />
      {open && (
        <Floating role="dialog" testId="hand-models" side="top" align="start" width={440} padding={0} onEscape={() => setOpen(false)} onOutside={opener.outside}>
          <ModelPanel
            seats={seats(models)}
            chosen={model ? { seat: model.seat, model: model.id } : null}
            // A model with levels stays open, so how much it thinks can be set right after.
            onPick={(seat, id) => {
              onPick({ model: { seat, id } })
              if (!models.find(one => one.seat === seat && one.id === id)?.thinking.length) setOpen(false)
            }}
            effort={model?.thinking.length ? { levels: model.thinking.map(level => ({ id: level, label: levelled(level) })), value: hand.thinking ?? model.thinking[0]!, onChange: thinking => onPick({ thinking }) } : undefined}
            onEscape={() => setOpen(false)}
            empty="No models there. Add a provider key in Settings."
            footer={model && (
              <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, padding: 6 }}>
                <PressButton testId="hand-model-auto" kind="quiet" onPress={() => { onPick({ model: undefined, thinking: undefined }); setOpen(false) }}>Let Superbot pick</PressButton>
              </div>
            )}
          />
        </Floating>
      )}
    </div>
  )
}
