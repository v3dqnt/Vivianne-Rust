// The two tables: what each model used, and what each day did. The window is laid out again on every frame, and a
// text per cell cost several frames' time: so the names stay one to a row (each cut off on its own), while each column
// of figures is one text with a line per row, set to the rows' height.
import type { UsageTable } from '../../bridge'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import { Card, Side, Title } from './parts'

const ROW = 30
/** How much wider the names' column is than a column of figures. */
const NAMES = 3.4

function Table({ table }: { table: UsageTable }) {
  const { colors, scale } = useLook()
  const row = ROW * scale
  const figures = table.headers.slice(1)
  const pad = { paddingLeft: 8, paddingRight: 8 } as const
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, minHeight: row, marginBottom: 4, ...pad }}>
        {table.headers.map((cell, at) => (
          <div key={at} style={{ display: 'flex', flexBasis: 0, flexGrow: at === 0 ? NAMES : 1, minWidth: 0, justifyContent: at === 0 ? 'start' : 'end' }}>
            <Text size="xs" tone="muted" weight={500} oneLine>{cell}</Text>
          </div>
        ))}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', position: 'relative', flexShrink: 0, gap: 8, ...pad }}>
        {/* The rows are told apart by a faint band on every other one. */}
        <div style={{ position: 'absolute', top: 0, left: 0, right: 0, display: 'flex', flexDirection: 'column' }}>
          {table.rows.map((_, at) => <div key={at} style={{ height: row, flexShrink: 0, borderRadius: 8, backgroundColor: at % 2 === 1 ? colors.surface2 : 'transparent' }} />)}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', flexBasis: 0, flexGrow: NAMES, minWidth: 0 }}>
          {table.rows.map((cells, at) => (
            <div key={at} style={{ display: 'flex', alignItems: 'center', height: row, flexShrink: 0, minWidth: 0 }}>
              <Text size="xs" oneLine>{cells[0] ?? ''}</Text>
            </div>
          ))}
        </div>
        {figures.map((_, column) => (
          <div key={column} style={{ display: 'flex', flexBasis: 0, flexGrow: 1, minWidth: 0, justifyContent: 'end' }}>
            <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: TYPE.label * scale, lineHeight: row, textAlign: 'right', whiteSpace: 'nowrap' }}>
              {table.rows.map(cells => cells[column + 1] ?? '').join('\n')}
            </text>
          </div>
        ))}
      </div>
    </div>
  )
}

export function Tables({ models, days }: { models: UsageTable; days: UsageTable }) {
  return (
    <Side>
      <Card wide={420}>
        <Title>By model</Title>
        <Table table={models} />
      </Card>
      <Card wide={420}>
        <Title>By day</Title>
        <Table table={days} />
      </Card>
    </Side>
  )
}
