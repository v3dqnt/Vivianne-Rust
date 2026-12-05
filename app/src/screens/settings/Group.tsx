// A group of settings as the old pages drew one: its name in small capitals over an outlined card.
import type { ReactNode } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export function Group({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8 * scale }}>
      {title && <text style={{ color: colors.inkMuted, fontFamily: 'Consolas', fontSize: 11 * scale }}>{title.toUpperCase()}</text>}
      {hint && <Text tone="muted">{hint}</Text>}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 * scale, padding: 20 * scale, borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairline }}>{children}</div>
    </div>
  )
}
