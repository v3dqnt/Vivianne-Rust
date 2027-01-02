// The skills on this computer, shown as groups by category (each folded until opened) or, while words are typed,
// as one list ranked by the same search the agent uses.
import { useState } from 'react'
import type { SkillRow } from '../../../bridge/types/skills'
import { PressButton } from '../../../ui/button'
import { Switch } from '../../../ui/controls'
import { Line } from '../../../ui/page'
import { Group } from '../Group'

/** How many skills a group draws at first, and adds with each press of Show more: a computer can hold thousands. */
export const PAGE = 20

/** The most of a skill's description a row shows: a long one is several lines of text drawn every frame. */
const BRIEF = 140
const brief = (text: string) => (text.length > BRIEF ? `${text.slice(0, BRIEF).trimEnd()}…` : text)

const ORIGIN: Record<string, string> = { own: 'Yours', project: 'This folder', claude: 'Claude Code' }

export interface Bucket {
  category: string
  rows: SkillRow[]
}

/** The skills grouped by category: the biggest group first, `Other` last. */
export function groupByCategory(rows: SkillRow[]): Bucket[] {
  const groups = new Map<string, SkillRow[]>()
  for (const row of rows) groups.set(row.category, [...(groups.get(row.category) ?? []), row])
  return [...groups.entries()]
    .map(([category, list]) => ({ category, rows: list }))
    .sort((a, b) => Number(a.category === 'Other') - Number(b.category === 'Other') || b.rows.length - a.rows.length || a.category.localeCompare(b.category))
}

interface Flips {
  flips: Record<string, boolean>
  onFlip: (name: string, on: boolean) => void
}

function SkillLine({ row, flips, onFlip }: Flips & { row: SkillRow }) {
  const origin = ORIGIN[row.origin] ?? `Plugin ${row.origin}`
  return (
    <Line label={row.name} hint={`${origin}${row.model_invocable ? '' : ` · for you to run with /${row.name}`}. ${brief(row.description)}`}>
      {row.model_invocable && <Switch testId={`skill-${row.name}`} label={row.name} on={flips[row.name] ?? row.on} onChange={on => onFlip(row.name, on)} />}
    </Line>
  )
}

/** One flat list, in the order given (a search's ranking). */
export function SkillRanked({ rows, flips, onFlip }: Flips & { rows: SkillRow[] }) {
  const [limit, setLimit] = useState(PAGE)
  return (
    <Group title={`${rows.length} found`}>
      {rows.slice(0, limit).map(row => <SkillLine key={`${row.origin}:${row.name}`} row={row} flips={flips} onFlip={onFlip} />)}
      {rows.length > limit && <PressButton testId="skills-more" kind="quiet" onPress={() => setLimit(now => now + PAGE)}>{`Show ${Math.min(PAGE, rows.length - limit)} more`}</PressButton>}
    </Group>
  )
}

function SkillBucket({ bucket, flips, onFlip }: Flips & { bucket: Bucket }) {
  const [open, setOpen] = useState(false)
  const [limit, setLimit] = useState(PAGE)
  return (
    <Group>
      <PressButton testId={`skills-group-${bucket.category}`} kind="quiet" onPress={() => setOpen(now => !now)}>{`${open ? '▾' : '▸'} ${bucket.category} · ${bucket.rows.length}`}</PressButton>
      {open && bucket.rows.slice(0, limit).map(row => <SkillLine key={`${row.origin}:${row.name}`} row={row} flips={flips} onFlip={onFlip} />)}
      {open && bucket.rows.length > limit && <PressButton testId={`skills-more-${bucket.category}`} kind="quiet" onPress={() => setLimit(now => now + PAGE)}>{`Show ${Math.min(PAGE, bucket.rows.length - limit)} more`}</PressButton>}
    </Group>
  )
}

/** Every skill in groups by category, each folded until pressed. */
export function SkillGroups({ rows, flips, onFlip }: Flips & { rows: SkillRow[] }) {
  return <>{groupByCategory(rows).map(bucket => <SkillBucket key={bucket.category} bucket={bucket} flips={flips} onFlip={onFlip} />)}</>
}
