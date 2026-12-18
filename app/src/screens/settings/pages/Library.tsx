// Skills, mods and the vault. Nothing is behind them yet: each shows what the old app showed.
import { useMemo, useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Switch } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Text } from '../../../ui/text'
import { Empty, Group } from '../Group'
import { Item, Lists, Pad, Section, TINT } from '../List'

function Filter({ label, testId, initial = '' }: { label: string; testId: string; initial?: string }) {
  const [text, setText] = useState(initial)
  return <Field testId={testId} label={label} placeholder={label} value={text} onChange={setText} />
}

/** How many skills are drawn at first, and added by each press of Show more: a computer can hold thousands. */
const PAGE = 20

/** The most of a skill's description a row shows: a long one is several lines of text drawn every frame. */
const BRIEF = 140
const brief = (text: string) => (text.length > BRIEF ? `${text.slice(0, BRIEF).trimEnd()}…` : text)

/** The last reading of the skills, kept a minute: finding them all on disk takes the better part of a second. */
let lately: { folder: string | undefined; at: number; rows: unknown } | null = null

const ORIGIN: Record<string, string> = { own: 'Yours', project: 'This folder', claude: 'Claude Code' }

/** The skills found on this computer, whoever made them, with a switch each for whether the agent may load it. */
export function SkillsPage({ api, folder }: PageProps) {
  const found = useResource(async () => {
    if (lately && lately.folder === folder && Date.now() - lately.at < 60_000) return lately.rows as ReturnType<typeof api.skills.page>
    // Let the page say it is reading before the disk is walked.
    await new Promise(done => setTimeout(done, 30))
    const rows = api.skills.page(folder)
    lately = { folder, at: Date.now(), rows }
    return rows
  })
  const [text, setText] = useState('')
  const [limit, setLimit] = useState(PAGE)
  // A switch is shown as set at once; reading every skill again to confirm it would stop the window for a second.
  const [flips, setFlips] = useState<Record<string, boolean>>({})
  const flip = (name: string, on: boolean) => {
    setFlips(now => ({ ...now, [name]: on }))
    void Promise.resolve()
      .then(() => api.skills.setEnabled(name, on))
      .catch(() => setFlips(now => Object.fromEntries(Object.entries(now).filter(([key]) => key !== name))))
  }
  const words = useMemo(() => text.toLowerCase().split(/\s+/).filter(Boolean), [text])
  // Each skill's words are joined and lowered once for the list, not again on every key typed in the filter.
  const searchable = useMemo(() => (found.data ?? []).map(row => ({ row, words: `${row.name} ${row.description}`.toLowerCase() })), [found.data])
  return (
    <>
      <Group title="Installed" hint="Skills the agent can load by name.">
        <Field testId="skill-search" label="Filter skills" placeholder="Filter skills" value={text} onChange={value => { setText(value); setLimit(PAGE) }} />
      </Group>
      <Read of={found}>
        {rows => {
          const shown = searchable.filter(one => words.every(word => one.words.includes(word))).map(one => one.row)
          if (rows.length === 0) return <Group><Empty>No skills found. Add a folder with a SKILL.md to ~/.viv/skills.</Empty></Group>
          return (
            <Group title={`${shown.length} of ${rows.length}`}>
              {shown.slice(0, limit).map(row => (
                <Line key={`${row.origin}:${row.name}`} label={row.name} hint={`${ORIGIN[row.origin] ?? `Plugin ${row.origin}`}${row.model_invocable ? '' : ' · for you to run with /' + row.name}. ${brief(row.description)}`}>
                  {row.model_invocable && <Switch testId={`skill-${row.name}`} label={row.name} on={flips[row.name] ?? row.on} onChange={on => flip(row.name, on)} />}
                </Line>
              ))}
              {shown.length > limit && (
                <PressButton testId="skills-more" kind="quiet" onPress={() => setLimit(now => now + PAGE)}>{`Show ${Math.min(PAGE, shown.length - limit)} more`}</PressButton>
              )}
            </Group>
          )
        }}
      </Read>
      <Group title="Find more" hint="Skills shared by other people."><Filter testId="hub-query" label="Search the hub" /></Group>
    </>
  )
}

export function ModsPage() {
  return (
    <Lists>
      <Section title="Mods" note="Change how the app looks and works">
        <Item icon="asterisk" color={TINT.pink} title="No mods installed" detail="Mods you add show up here" />
      </Section>
      <Section title="Guides repository" note="Where shared mods and guides come from">
        <Pad><Filter testId="guides-repo" label="Guides repository" initial="https://github.com/v3dqnt/vivianne-guides" /></Pad>
      </Section>
      <Section title="Made by Vivianne" note="Tools the agent wrote for itself">
        <Item icon="bot" color={TINT.indigo} title="None yet" detail="Tools the agent writes are kept here" />
      </Section>
    </Lists>
  )
}

export function VaultPage() {
  return (
    <Lists>
      <Section title="Vault" note="Used by name, never shown in chat">
        <Item icon="eye" color={TINT.teal} title="Nothing saved yet" detail="Keys and passwords the agent may use" />
      </Section>
    </Lists>
  )
}
