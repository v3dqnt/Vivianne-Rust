// A box for a key or token. GPUIX has no password input, so the letters are drawn in no colour and only their number
// is said. What is typed is handed on once and the box is emptied.
import { useState } from 'react'
import { PressButton } from './button'
import { Text } from './text'
import { sunk } from './raised'
import { radius, useLook } from './theme'

export function Secret({ label, action, onKeep, testId }: { label: string; action: string; onKeep: (secret: string) => Promise<boolean> | boolean; testId: string }) {
  const { colors, dark } = useLook()
  const [secret, setSecret] = useState('')
  const [focused, setFocused] = useState(false)
  const keep = async () => {
    const typed = secret.trim()
    if (typed && (await onKeep(typed))) setSecret('')
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: 180, paddingLeft: 10, paddingRight: 10, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, backgroundColor: colors.recess, boxShadow: sunk(dark), outlineWidth: focused ? 2 : 0, outlineColor: colors.accentText }}>
        <input testId={testId} aria-label={label} value={secret} placeholder={label} onChange={event => setSecret(event.value ?? '')} onSubmit={() => void keep()} onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} theme={{ caret: colors.accentText }} style={{ color: secret ? '#00000000' : colors.ink, fontSize: 13, lineHeight: 20, userSelect: 'none' }} />
      </div>
      {secret && <Text size="xs" tone="subtle">{`${secret.length} characters`}</Text>}
      <PressButton testId={`${testId}-keep`} onPress={() => void keep()}>{action}</PressButton>
    </div>
  )
}
