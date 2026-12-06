// How the app looks. What is saved is saved as it is picked, and drawn at once.
import { useState } from 'react'
import type { Appearance } from '../../../bridge'
import { Switch } from '../../../ui/controls'
import { Dropdown, Stepper } from '../../../ui/dropdown'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { useRelook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Group } from '../Group'

const MODES = [{ id: 'dark', label: 'Dark' }, { id: 'light', label: 'Light' }, { id: 'system', label: 'Match the system' }] as const
const DENSITIES = [{ id: 'comfortable', label: 'Comfortable' }, { id: 'compact', label: 'Compact' }] as const
const WIDTHS = [{ id: 'narrow', label: 'Narrow' }, { id: 'normal', label: 'Normal' }, { id: 'wide', label: 'Wide' }] as const
const VISUALS = [{ id: 'helps', label: 'When it helps' }, { id: 'always', label: 'Always' }, { id: 'never', label: 'Never' }] as const
const MOVES = [{ id: 'busy', label: 'While the agent works' }, { id: 'always', label: 'Always' }, { id: 'never', label: 'Never' }] as const
const FACES = [{ id: 'round', label: 'Round' }, { id: 'square', label: 'Square' }, { id: 'sleepy', label: 'Sleepy' }, { id: 'spark', label: 'Spark' }] as const

/** The companion and reading aloud are not saved yet, as in the old app: they hold while the page is open. */
function Unsaved() {
  const [aloud, setAloud] = useState(false)
  const [size, setSize] = useState(1)
  const [moves, setMoves] = useState<(typeof MOVES)[number]['id']>('busy')
  const [face, setFace] = useState<(typeof FACES)[number]['id']>('round')
  return {
    aloud: (
      <Line label="Read replies aloud" hint="Speak each reply when it finishes.">
        <Switch testId="read-aloud" label="Read replies aloud" on={aloud} onChange={setAloud} />
      </Line>
    ),
    companion: (
      <Group title="Companion" hint="A small character shown in the app.">
        <Line label="Size" hint="How big the companion is."><Stepper testId="companion-size" label="Size" value={size} min={0.5} max={2} step={0.1} onChange={setSize} /></Line>
        <Line label="Moves" hint="When the companion moves."><Dropdown testId="moves" label="Moves" options={MOVES} value={moves} onPick={setMoves} /></Line>
        <Line label="Face" hint="Which face the companion wears."><Dropdown testId="face" label="Face" options={FACES} value={face} onPick={setFace} /></Line>
      </Group>
    ),
  }
}

export function AppearancePage({ api }: PageProps) {
  const of = useResource(() => api.settings.appearance())
  const relook = useRelook()
  const unsaved = Unsaved()
  // Laid over what is saved now, not over what the page last read: two quick picks both hold.
  const save = (change: Partial<Appearance>) =>
    void of.run('Saving', () => {
      api.settings.setAppearance({ ...api.settings.appearance(), ...change })
      relook()
    })
  return (
    <Read of={of}>
      {look => (
        <>
          <Group title="Theme" hint="Colours and size of the app.">
            <Line label="Mode" hint="Dark, light, or match the system.">
              <Dropdown testId="mode" label="Mode" options={MODES} value={look.mode} onPick={mode => save({ mode })} />
            </Line>
            <Line label="Interface size" hint="Makes text and controls larger or smaller.">
              <Stepper testId="scale" label="Interface size" value={look.scale} min={0.8} max={1.4} step={0.05} onChange={scale => save({ scale })} />
            </Line>
          </Group>
          <Group title="Chat" hint="How conversations look.">
            <Line label="Density" hint="How much room there is between messages.">
              <Dropdown testId="density" label="Density" options={DENSITIES} value={look.density} onPick={density => save({ density })} />
            </Line>
            <Line label="Width" hint="How wide the conversation column is.">
              <Dropdown testId="width" label="Width" options={WIDTHS} value={look.width} onPick={width => save({ width })} />
            </Line>
            <Line label="Visual replies" hint="Draws charts in chat instead of describing them.">
              <Dropdown testId="visuals" label="Visual replies" options={VISUALS} value={look.visuals} onPick={visuals => save({ visuals })} />
            </Line>
            {unsaved.aloud}
          </Group>
          {unsaved.companion}
        </>
      )}
    </Read>
  )
}
