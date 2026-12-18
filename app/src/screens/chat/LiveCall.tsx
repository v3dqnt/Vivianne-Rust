// The message box while a live call runs: nothing to type into. A breathing dot says the microphone is open, a line says
// what the call is doing, the words of the conversation follow, and one button ends it.
import { useEffect, useState } from 'react'
import { motion } from '@gpuix/react'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { VoiceState } from './voice'

/** What the call is doing, in a word or two. */
export function callStatus(call: VoiceState, working: boolean): string {
  if (!call.ready) return 'Connecting…'
  if (working) return 'Working on it…'
  if (call.said) return 'Vivianne'
  if (call.heard) return 'Heard you'
  return 'Listening'
}

/** The dot is full while the microphone waits and breathes slowly; held still when motion is reduced. */
function Breath({ on }: { on: boolean }) {
  const { colors, reducedMotion } = useLook()
  const [high, setHigh] = useState(true)
  useEffect(() => {
    if (!on || reducedMotion) return
    const turn = setInterval(() => setHigh(up => !up), 900)
    return () => clearInterval(turn)
  }, [on, reducedMotion])
  const lit = !on || reducedMotion || high
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 14, height: 14, flexShrink: 0 }}>
      <motion.div animate={{ opacity: lit ? 1 : 0.3 }} transition={{ duration: 0.9, ease: [0.37, 0, 0.63, 1] }} style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: colors.accent }} />
    </div>
  )
}

export function LiveCall({ call, working, onEnd }: { call: VoiceState; working: boolean; onEnd: () => void }) {
  const { scale } = useLook()
  const nothing = !call.said && !call.heard
  return (
    <div testId="live-call" style={{ display: 'flex', flexDirection: 'column', gap: 10, paddingLeft: 8, paddingRight: 4, paddingTop: 6, paddingBottom: 2 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, minWidth: 0 }}>
          <Breath on={call.ready && !working} />
          <Text testId="live-status" tone="accent" weight={500}>{callStatus(call, working)}</Text>
        </div>
        <IconButton testId="live-end" icon="stop" label="End the conversation" primary round box={28 * scale} glyph={16 * scale} onPress={onEnd} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, maxHeight: 150 * scale, overflow: 'hidden', paddingBottom: 8 }}>
        {nothing && <Text tone="subtle">{call.ready ? 'Say what you want done. It goes to the agent in this thread.' : 'Opening the microphone…'}</Text>}
        {call.heard && <Text testId="live-heard" tone="muted">{call.heard}</Text>}
        {call.said && <Text testId="live-said" size="base">{call.said}</Text>}
      </div>
    </div>
  )
}
