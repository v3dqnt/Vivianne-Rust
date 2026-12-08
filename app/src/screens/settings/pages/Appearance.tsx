// How the app looks. What is saved is saved as it is picked, and drawn at once. Each choice shows what it does: the
// theme as small windows, the chat as a few lines that take the density and width picked.
import { memo, useState } from 'react'
import type { Appearance } from '../../../bridge'
import { Choice, Switch } from '../../../ui/controls'
import { Stepper } from '../../../ui/dropdown'
import { Icon } from '../../../ui/icon'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { radius, useLook, useRelook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section, TINT } from '../List'
import { MiniWindow, PictureChoice } from '../Pictures'

const DENSITIES = [{ id: 'comfortable', label: 'Comfortable' }, { id: 'compact', label: 'Compact' }] as const
const WIDTHS = [{ id: 'narrow', label: 'Narrow' }, { id: 'normal', label: 'Normal' }, { id: 'wide', label: 'Wide' }] as const
const VISUALS = [{ id: 'helps', label: 'When it helps' }, { id: 'always', label: 'Always' }, { id: 'never', label: 'Never' }] as const
const MOVES = [{ id: 'busy', label: 'While working' }, { id: 'always', label: 'Always' }, { id: 'never', label: 'Never' }] as const
const FACES = [{ id: 'round', label: 'Round' }, { id: 'square', label: 'Square' }, { id: 'sleepy', label: 'Sleepy' }, { id: 'spark', label: 'Spark' }] as const
type Face = (typeof FACES)[number]['id']

/** How wide the conversation column is, as a share of the preview. */
const SHARE = { narrow: '56%', normal: '74%', wide: '94%' } as const

/** A few lines of a conversation, spaced and as wide as the choices say. */
const ChatPreview = memo(function ChatPreview({ density, width }: { density: Appearance['density']; width: Appearance['width'] }) {
  const { colors } = useLook()
  const gap = density === 'compact' ? 6 : 14
  const line = (w: string | number, tone = colors.surface3) => <div style={{ display: 'flex', flexShrink: 0, width: w, height: 7, borderRadius: 4, backgroundColor: tone }} />
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, margin: 4, paddingTop: 18, paddingBottom: 18, borderRadius: radius.surface, backgroundColor: colors.canvas }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap, width: SHARE[width] }}>
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
          <div style={{ display: 'flex', paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, borderRadius: 12, backgroundColor: colors.surface2 }}>{line(120, colors.inkSubtle)}</div>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: gap / 2 }}>
          {line('92%')}
          {line('84%')}
          {line('60%')}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: gap / 2 }}>
          {line('88%')}
          {line('40%')}
        </div>
      </div>
    </div>
  )
})

/** The companion's face, drawn small. */
const FaceDrawing = memo(function FaceDrawing({ face }: { face: Face }) {
  const { colors } = useLook()
  const eye = (sleepy: boolean) => <div style={{ display: 'flex', width: sleepy ? 9 : 6, height: sleepy ? 2 : 6, borderRadius: 3, backgroundColor: colors.canvas }} />
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: '100%', height: 76, backgroundColor: colors.surface2 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8, width: 40, height: 40, borderRadius: face === 'square' ? 9 : 20, backgroundColor: colors.ink }}>
        {face === 'spark' ? <Icon name="asterisk" color={colors.canvas} size={20} /> : <>{eye(face === 'sleepy')}{eye(face === 'sleepy')}</>}
      </div>
    </div>
  )
})

export function AppearancePage({ api }: PageProps) {
  const of = useResource(() => api.settings.appearance())
  const relook = useRelook()
  // The companion and reading aloud are not saved yet, as in the old app: they hold while the page is open.
  const [aloud, setAloud] = useState(false)
  const [size, setSize] = useState(1)
  const [moves, setMoves] = useState<(typeof MOVES)[number]['id']>('busy')
  const [face, setFace] = useState<Face>('round')
  // Laid over what is saved now, not over what the page last read: two quick picks both hold.
  const save = (change: Partial<Appearance>) =>
    void of.run('Saving', () => {
      api.settings.setAppearance({ ...api.settings.appearance(), ...change })
      relook()
    })
  return (
    <Read of={of}>
      {look => (
        <Lists>
          <Section title="Theme">
            <Pad>
              <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', flexShrink: 0 }}>
                <PictureChoice testId="mode-dark" label="Dark" on={look.mode === 'dark'} onPick={() => save({ mode: 'dark' })} width="31.5%"><MiniWindow tone="dark" /></PictureChoice>
                <PictureChoice testId="mode-light" label="Light" on={look.mode === 'light'} onPick={() => save({ mode: 'light' })} width="31.5%"><MiniWindow tone="light" /></PictureChoice>
                <PictureChoice testId="mode-system" label="Match the system" on={look.mode === 'system'} onPick={() => save({ mode: 'system' })} width="31.5%">
                  <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
                    <div style={{ display: 'flex', width: '50%', overflow: 'hidden' }}><MiniWindow tone="dark" /></div>
                    <div style={{ display: 'flex', width: '50%', overflow: 'hidden' }}><MiniWindow tone="light" side="right" /></div>
                  </div>
                </PictureChoice>
              </div>
            </Pad>
            <Item icon="frame" color={TINT.indigo} title="Interface size" detail={`Text and controls at ${Math.round(look.scale * 100)}%`} end={
              <Stepper testId="scale" label="Interface size" value={look.scale} min={0.8} max={1.4} step={0.05} onChange={scale => save({ scale })} />
            } />
          </Section>

          <Section title="Chat" note="The preview follows your picks">
            <ChatPreview density={look.density} width={look.width} />
            <Item icon="dashboard" color={TINT.teal} title="Density" detail="Room between messages" end={
              <Choice testId="density" options={DENSITIES} value={look.density} onPick={density => save({ density })} />
            } />
            <Item icon="panel" color={TINT.blue} title="Width" detail="How wide the conversation is" end={
              <Choice testId="width" options={WIDTHS} value={look.width} onPick={width => save({ width })} />
            } />
            <Item icon="chart" color={TINT.orange} title="Visual replies" detail="Charts in chat, not descriptions" end={
              <Choice testId="visuals" options={VISUALS} value={look.visuals} onPick={visuals => save({ visuals })} />
            } />
            <Item icon="mic" color={TINT.pink} title="Read replies aloud" detail="Speak each reply when it finishes" end={
              <Switch testId="read-aloud" label="Read replies aloud" on={aloud} onChange={setAloud} />
            } />
          </Section>

          <Section title="Companion" note="A small character in the app">
            <Pad>
              <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', flexShrink: 0 }}>
                {FACES.map(option => (
                  <PictureChoice key={option.id} testId={`face-${option.id}`} label={option.label} on={face === option.id} onPick={() => setFace(option.id)} width="23.5%">
                    <FaceDrawing face={option.id} />
                  </PictureChoice>
                ))}
              </div>
            </Pad>
            <Item icon="frame" color={TINT.green} title="Size" detail={`${Math.round(size * 100)}% of its usual size`} end={
              <Stepper testId="companion-size" label="Size" value={size} min={0.5} max={2} step={0.1} onChange={setSize} />
            } />
            <Item icon="heart" color={TINT.red} title="Moves" detail="When the companion moves" end={
              <Choice testId="moves" options={MOVES} value={moves} onPick={setMoves} />
            } />
          </Section>
        </Lists>
      )}
    </Read>
  )
}
