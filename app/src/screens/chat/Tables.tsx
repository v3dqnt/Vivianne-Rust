// A table, drawn by hand so it looks like one: a card a step above the page, a header row on a ground of its own with
// the column names in the second typeface, rows divided by a hair, and each column set the way the markdown aligned it.
// Cells wrap; nothing scrolls sideways. A column takes room in proportion to what is in it.
import { useState } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Inline } from './Inline'
import { tableOf, type Align } from './listing'

const JUSTIFY: Record<Align, 'start' | 'center' | 'end'> = { left: 'start', center: 'center', right: 'end' }

export function Table({ source }: { source: string }) {
  const { colors } = useLook()
  const [over, setOver] = useState<number | null>(null)
  const table = tableOf(source)
  if (!table) return <Inline text={source} />
  // The share of the width each column asks for: its longest cell, kept between a name and a sentence.
  const wants = table.head.map((head, at) => Math.min(40, Math.max(7, head.length, ...table.rows.map(row => row[at]!.length))))
  const cell = (at: number) => ({ display: 'flex', flexDirection: 'row', alignItems: 'center', flexGrow: wants[at]!, flexBasis: 0, minWidth: 0, paddingLeft: 14, paddingRight: 14 }) as const
  return (
    <div testId="table" role="table" style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, overflow: 'hidden', borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <div role="row" style={{ display: 'flex', flexDirection: 'row', paddingTop: 10, paddingBottom: 10, backgroundColor: colors.surface2 }}>
        {table.head.map((head, at) => (
          <div key={at} role="columnheader" style={{ ...cell(at), justifyContent: JUSTIFY[table.align[at]!] }}>
            <Text size="sm" weight={600} tone="muted" second>{head}</Text>
          </div>
        ))}
      </div>
      {table.rows.map((row, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'column' }}>
          <div style={{ display: 'flex', height: 1, backgroundColor: colors.hairline }} />
          <div role="row" onMouseEnter={() => setOver(at)} onMouseLeave={() => setOver(now => (now === at ? null : now))} style={{ display: 'flex', flexDirection: 'row', paddingTop: 10, paddingBottom: 10, backgroundColor: over === at ? colors.surface2 : '#00000000' }}>
            {row.map((text, column) => (
              <div key={column} role="cell" style={{ ...cell(column), justifyContent: JUSTIFY[table.align[column]!] }}>
                {table.align[column] !== 'left' && !/[`*_\[~<]/.test(text) ? <Text size="sm">{text}</Text> : <Inline text={text} size={14} />}
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  )
}
