// Code, wrapped: a long line goes on under itself and never off to the side. The library's own code and diff blocks
// cannot wrap, so lines are drawn here as text; they are not syntax-coloured.
import { useLook } from './theme'
import { fill } from './layout'

/** More lines than this in a box of fixed height, and only the ones in sight are laid out. */
const MANY = 200

export function CodeLine({ text, color, wash }: { text: string; color?: string; wash?: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, flexShrink: 0, ...(wash ? { backgroundColor: wash } : {}) }}>
      <text style={{ color: color ?? colors.ink, fontFamily: 'Consolas', fontSize: 12 * scale, lineHeight: 18 * scale }}>{text || ' '}</text>
    </div>
  )
}

/** `tall` is the height a very long piece is held to, and scrolls in. */
export function CodeLines({ code, color, tall }: { code: string; color?: string; tall?: number }) {
  const { colors } = useLook()
  const lines = code.replace(/\n$/, '').split('\n')
  const drawn = lines.map((line, at) => <CodeLine key={at} text={line.replace(/\r$/, '')} color={color} />)
  if (tall && lines.length > MANY) {
    return <virtual-list estimatedItemHeight={18} style={{ ...fill, width: '100%', height: tall, scrollbarColor: colors.hairlineStrong }}>{drawn}</virtual-list>
  }
  return <div style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, flexShrink: 0 }}>{drawn}</div>
}
