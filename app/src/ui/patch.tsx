// A unified diff, wrapped. What was added and taken out carries its sign and a wash of its colour. The element around
// it carries the whole text, for a screen reader.
import { CodeLine } from './code'
import { diffLines, type DiffLine } from './diffLines'
import { useLook } from './theme'
import { fill } from './layout'

function Line({ line }: { line: DiffLine }) {
  const { colors, scale } = useLook()
  if (line.kind === 'file') {
    return (
      <div style={{ display: 'flex', width: '100%', flexShrink: 0, paddingTop: 8, paddingBottom: 4, paddingLeft: 8 }}>
        <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 * scale, fontWeight: 700 }}>{line.text}</text>
      </div>
    )
  }
  const sign = line.kind === 'added' ? '+' : line.kind === 'removed' ? '-' : ' '
  const color = line.kind === 'added' ? colors.success : line.kind === 'removed' ? colors.danger : line.kind === 'kept' ? colors.ink : colors.inkSubtle
  const wash = line.kind === 'added' ? `${colors.success}1f` : line.kind === 'removed' ? `${colors.danger}1f` : undefined
  return (
    <div style={{ display: 'flex', flexDirection: 'row', width: '100%', flexShrink: 0, gap: 8, paddingLeft: 8, paddingRight: 8, ...(wash ? { backgroundColor: wash } : {}) }}>
      <div style={{ display: 'flex', justifyContent: 'end', width: 36 * scale, flexShrink: 0 }}>
        <text style={{ color: colors.inkSubtle, fontFamily: 'Consolas', fontSize: 12 * scale, lineHeight: 18 * scale }}>{line.number === undefined ? ' ' : String(line.number)}</text>
      </div>
      <text style={{ color, fontFamily: 'Consolas', fontSize: 12 * scale, lineHeight: 18 * scale }}>{sign}</text>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
        <CodeLine text={line.text} color={color} />
      </div>
    </div>
  )
}

export function Patch({ patch, scroll, testId }: { patch: string; scroll?: boolean; testId?: string }) {
  const { colors } = useLook()
  const size = scroll ? fill : { width: '100%' } as const
  const lines = diffLines(patch).map((line, at) => <Line key={at} line={line} />)
  return (
    <div testId={testId} role="document" aria-label={patch.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...size }}>
      {scroll ? <virtual-list estimatedItemHeight={18} style={{ ...fill, width: '100%', scrollbarColor: colors.hairlineStrong }}>{lines}</virtual-list> : lines}
    </div>
  )
}
