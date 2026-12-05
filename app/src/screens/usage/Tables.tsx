// The two tables: what each model used, and what each day did.
import type { UsageTable } from '../../bridge'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Card, Side, Title } from './parts'

function Table({ table }: { table: UsageTable }) {
  const { colors, scale } = useLook()
  // Only the heading is ruled off; the rows are told apart by a faint band on every other one.
  const row = (cells: string[], head: boolean, key: number) => (
    <div key={key} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, minHeight: 30 * scale, paddingLeft: 8, paddingRight: 8, borderRadius: 6, ...(head ? { borderBottomWidth: 1, borderColor: colors.hairline, borderRadius: 0, marginBottom: 4 } : key % 2 === 1 ? { backgroundColor: colors.surface2 } : {}) }}>
      {cells.map((cell, at) => (
        <div key={at} style={{ display: 'flex', flexBasis: 0, flexGrow: at === 0 ? 3.4 : 1, minWidth: 0, justifyContent: at === 0 ? 'start' : 'end' }}>
          <Text size="xs" tone={head ? 'muted' : 'ink'} weight={head ? 500 : 400} mono={!head && at > 0} oneLine>{cell}</Text>
        </div>
      ))}
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      {row(table.headers, true, -1)}
      {table.rows.map((cells, at) => row(cells, false, at))}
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
