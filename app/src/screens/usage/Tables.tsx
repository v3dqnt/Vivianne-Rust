// The two tables: what each model used, and what each day did. The window is laid out again on every frame, and a
// text per cell cost several frames' time: so the names stay one to a row (each cut off on its own), while each column
// of figures is one text with a line per row, set to the rows' height, in the second typeface like other figures.
import { useState } from 'react'
import { Choice } from '../../ui/controls'
import type { UsageTable } from '../../bridge'
import { Text } from '../../ui/text'
import { SECONDARY, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import { Card, Title } from './parts'

const ROW = 32
/** Short headings, so a column is as wide as its figures and not its name. The full names are in the totals' note. */
const SHORT: Record<string, string> = {
  Requests: 'Reqs', 'Cache read': 'Cached', 'Cache write': 'Written', Processed: 'Total', 'Est. cost': 'Cost',
}
/** About how wide one character of the figures is, at the label size, in px. */
const CHAR = 7.4

function Table({ table }: { table: UsageTable }) {
  const { colors, scale } = useLook()
  const row = ROW * scale
  const headers = table.headers.map((h, at) => (at === 0 ? h : SHORT[h] ?? h))
  // Each column of figures is as wide as its longest cell, heading included, so nothing runs into its neighbour.
  const widths = headers.slice(1).map((h, column) => {
    const longest = Math.max(h.length, ...table.rows.map(cells => (cells[column + 1] ?? '').length))
    return Math.ceil(longest * CHAR * scale) + 6
  })
  const pad = { paddingLeft: 10, paddingRight: 10 } as const
  const gap = 14
  const figure = { color: colors.ink, fontFamily: SECONDARY, fontWeight: 500, fontSize: TYPE.label * scale, lineHeight: row, textAlign: 'right', whiteSpace: 'nowrap' } as const
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap, minHeight: row, marginBottom: 4, ...pad }}>
        {headers.map((cell, at) => (
          <div key={at} style={at === 0
            ? { display: 'flex', flexGrow: 1, flexShrink: 1, minWidth: 0 }
            : { display: 'flex', width: widths[at - 1], flexShrink: 0, justifyContent: 'end' }}>
            <Text size="xs" tone="muted" weight={600} oneLine>{cell}</Text>
          </div>
        ))}
      </div>
      <div style={{ height: 1, flexShrink: 0, marginBottom: 4, backgroundColor: colors.hairline }} />
      <div style={{ display: 'flex', flexDirection: 'row', position: 'relative', flexShrink: 0, gap, ...pad }}>
        {/* The rows are told apart by a faint band on every other one. */}
        <div style={{ position: 'absolute', top: 0, left: 0, right: 0, display: 'flex', flexDirection: 'column' }}>
          {table.rows.map((_, at) => <div key={at} style={{ height: row, flexShrink: 0, borderRadius: 8, backgroundColor: at % 2 === 1 ? colors.surface2 : 'transparent' }} />)}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexShrink: 1, minWidth: 0 }}>
          {table.rows.map((cells, at) => (
            <div key={at} style={{ display: 'flex', alignItems: 'center', height: row, flexShrink: 0, minWidth: 0 }}>
              <Text size="xs" oneLine>{cells[0] ?? ''}</Text>
            </div>
          ))}
        </div>
        {widths.map((width, column) => (
          <div key={column} style={{ display: 'flex', width, flexShrink: 0, justifyContent: 'end' }}>
            {/* The total and the cost are what is compared; the parts that make them up sit back. */}
            <text style={column < widths.length - 2 ? { ...figure, color: colors.inkSubtle } : figure}>{table.rows.map(cells => cells[column + 1] ?? '').join(String.fromCharCode(10))}</text>
          </div>
        ))}
      </div>
    </div>
  )
}

/** One table, and a switch between what each model used and what each day did. */
export function Tables({ models, days }: { models: UsageTable; days: UsageTable }) {
  const [by, setBy] = useState<'model' | 'day'>('model')
  return (
    <Card>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
        <Title>{by === 'model' ? 'By model' : 'By day'}</Title>
        <Choice testId="usage-by" value={by} onPick={setBy} options={[{ id: 'model', label: 'By model' }, { id: 'day', label: 'By day' }]} />
      </div>
      <Table table={by === 'model' ? models : days} />
    </Card>
  )
}
