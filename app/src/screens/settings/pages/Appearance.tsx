// How the app looks. Saved as picked, and drawn at once.
import type { Appearance } from '../../../bridge'
import { Choice } from '../../../ui/controls'
import { Line, Read, Section } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { useRelook } from '../../../ui/theme'
import type { PageProps } from '../backend'

const SCALES = ['0.9', '1', '1.1', '1.2', '1.35'] as const

export function AppearancePage({ api }: PageProps) {
  const of = useResource(() => api.settings.appearance())
  const relook = useRelook()
  const save = (next: Appearance) =>
    void of.run('Saving', () => {
      api.settings.setAppearance(next)
      relook()
    })
  return (
    <Read of={of}>
      {look => (
        <Section>
          <Line label="Colours" hint="“Match the system” draws dark: the interface cannot read the system's choice yet.">
            <Choice testId="mode" value={look.mode} onPick={mode => save({ ...look, mode })} options={[{ id: 'dark', label: 'Dark' }, { id: 'light', label: 'Light' }, { id: 'system', label: 'Match the system' }] as const} />
          </Line>
          <Line label="Text size">
            <Choice testId="scale" value={String(look.scale)} onPick={scale => save({ ...look, scale: Number(scale) })} options={SCALES.map(id => ({ id: id as string, label: `${Math.round(Number(id) * 100)}%` }))} />
          </Line>
          <Line label="Spacing">
            <Choice testId="density" value={look.density} onPick={density => save({ ...look, density })} options={[{ id: 'comfortable', label: 'Comfortable' }, { id: 'compact', label: 'Compact' }] as const} />
          </Line>
          <Line label="Conversation width">
            <Choice testId="width" value={look.width} onPick={width => save({ ...look, width })} options={[{ id: 'narrow', label: 'Narrow' }, { id: 'normal', label: 'Normal' }, { id: 'wide', label: 'Wide' }] as const} />
          </Line>
          <Line label="Visual replies">
            <Choice testId="visuals" value={look.visuals} onPick={visuals => save({ ...look, visuals })} options={[{ id: 'helps', label: 'When they help' }, { id: 'always', label: 'Often' }, { id: 'never', label: 'Never' }] as const} />
          </Line>
        </Section>
      )}
    </Read>
  )
}
