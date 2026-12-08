// Choices shown as small pictures of the window: a theme, which side the sidebar is on. Drawn from plain boxes, so
// they need no image and follow nothing but what they show.
import { memo, type ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

const DARK = { ground: '#1c1c1c', side: '#121212', line: '#3b3b3b', strong: '#8a8a8a', box: '#2a2a2a' }
const LIGHT = { ground: '#f7f7f7', side: '#e9e9e9', line: '#cfcfcf', strong: '#6b6b6b', box: '#ffffff' }

function MiniWindowView({ tone = 'dark', side = 'left', height = 92 }: { tone?: 'dark' | 'light'; side?: 'left' | 'right'; height?: number }) {
  const c = tone === 'dark' ? DARK : LIGHT
  const bar = (width: string | number, color = c.line) => <div style={{ display: 'flex', flexShrink: 0, width, height: 5, borderRadius: 3, backgroundColor: color }} />
  const sidebar = (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6, width: '28%', flexShrink: 0, padding: 8, backgroundColor: c.side }}>
      {bar('70%', c.strong)}
      {bar('85%')}
      {bar('60%')}
      {bar('75%')}
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'row', width: '100%', height, flexShrink: 0, overflow: 'hidden', backgroundColor: c.ground }}>
      {side === 'left' && sidebar}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 6, padding: 10 }}>
        {bar('55%')}
        {bar('80%')}
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>{bar('45%', c.strong)}</div>
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <div style={{ display: 'flex', height: 14, flexShrink: 0, borderRadius: 4, backgroundColor: c.box }} />
      </div>
      {side === 'right' && sidebar}
    </div>
  )
}

/** A window, small: the sidebar with a few rows, a column of message lines, and the message box at its foot. */
export const MiniWindow = memo(MiniWindowView)

/** One picture among several to pick from: the picture framed, ringed when picked, its name under it. The button lies
 * over it and holds nothing, so whatever the picture draws cannot take the press. */
export const PictureChoice = memo(function PictureChoice({ testId, label, on, onPick, width, children }: { testId: string; label: string; on: boolean; onPick: () => void; width: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', gap: 8, width, minWidth: 0, flexShrink: 0 }}>
      <div style={{ display: 'flex', flexShrink: 0, padding: 2, borderRadius: radius.surface + 2, backgroundColor: on ? colors.accentText : colors.surface3 }}>
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0, overflow: 'hidden', borderRadius: radius.surface }}>{children}</div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'center' }}>
        <Text size="sm" tone={on ? 'ink' : 'muted'} weight={on ? 600 : 400}>{label}</Text>
      </div>
      <Button
        testId={testId}
        aria-label={label}
        aria-selected={on}
        onClick={onPick}
        style={{ display: 'flex', position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius.surface, cursor: 'pointer', hover: { backgroundColor: `${colors.ink}0d` }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      />
    </div>
  )
})
