// The message box while a live call runs: nothing to type into. A line says what the call is doing, the words follow, and one
// button ends it; the light over the box is `Waveform`. The mode, model and thinking stay in reach.
import type { ReactNode } from 'react'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LEADING, TYPE } from '../../ui/typeset'
import type { VoiceState } from './voice'

/** How many lines of the conversation are in sight. Whole lines, so none is cut through at any text size. */
const LINES = 5

/** What the call is doing, in a word or two. */
export function callStatus(call: VoiceState, working: boolean): string {
  if (!call.ready) return 'Connecting…'
  if (working) return 'Working on it…'
  if (call.said) return 'Vivianne'
  if (call.heard) return 'Heard you'
  return 'Listening'
}

export function LiveCall({ call, working, onEnd, controls }: { call: VoiceState; working: boolean; onEnd: () => void; controls?: ReactNode }) {
  const { scale } = useLook()
  const nothing = !call.said && !call.heard
  return (
    <div testId="live-call" style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'flex-start', justifyContent: 'space-between', gap: 16 }}>
        {/* Tall enough for a sentence each from the start, so the box does not jump as the first words come. */}
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, flexGrow: 1, minWidth: 0, minHeight: 80 * scale, paddingLeft: 8, paddingTop: 4, paddingBottom: 8 }}>
          <Text testId="live-status" size="label" tone="subtle" weight={500}>{callStatus(call, working)}</Text>
          {/* Past its greatest height the oldest words leave at the top: what is being said now is always in sight. */}
          <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'flex-end', maxHeight: LINES * Math.round(TYPE.body * LEADING.body * scale), overflow: 'hidden' }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, flexShrink: 0 }}>
              {nothing && <Text size="base" tone="muted">{call.ready ? 'Say what you want done. It goes to the agent in this thread.' : 'Opening the microphone…'}</Text>}
              {call.heard && <Text testId="live-heard" size={call.said ? 'sm' : 'base'} tone={call.said ? 'subtle' : 'ink'}>{call.heard}</Text>}
              {call.said && <Text testId="live-said" size="base">{call.said}</Text>}
            </div>
          </div>
        </div>
        <IconButton testId="live-end" icon="stop" label="End the conversation" primary round box={28 * scale} glyph={16 * scale} onPress={onEnd} />
      </div>
      {/* The access mode, the model and its thinking level stay in reach, so the agent can be changed without hanging up. */}
      {controls && <div testId="live-controls" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8, minWidth: 0 }}>{controls}</div>}
    </div>
  )
}
