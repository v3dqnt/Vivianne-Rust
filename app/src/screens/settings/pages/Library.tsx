// Skills, mods and the vault. Nothing is behind them yet: each shows what the old app showed.
import { useMemo, useState } from 'react'
import { Field } from '../../../ui/field'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Text } from '../../../ui/text'
import { Empty, Group } from '../Group'
import { Item, Lists, Pad, Section, TINT } from '../List'
import { SkillGroups, SkillRanked } from './SkillList'

function Filter({ label, testId, initial = '' }: { label: string; testId: string; initial?: string }) {
  const [text, setText] = useState(initial)
  return <Field testId={testId} label={label} placeholder={label} value={text} onChange={setText} />
}

/** The last reading of the skills, kept a minute: finding them all on disk takes the better part of a second. */
let lately: { folder: string | undefined; at: number; rows: unknown } | null = null

/** The skills found on this computer, whoever made them, in groups by category, with a switch each for whether the agent may load it. */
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
  // A switch is shown as set at once; reading every skill again to confirm it would stop the window for a second.
  const [flips, setFlips] = useState<Record<string, boolean>>({})
  const flip = (name: string, on: boolean) => {
    setFlips(now => ({ ...now, [name]: on }))
    void Promise.resolve()
      .then(() => api.skills.setEnabled(name, on))
      .catch(() => setFlips(now => Object.fromEntries(Object.entries(now).filter(([key]) => key !== name))))
  }
  // The words are ranked by the agent's own search, so what is found here is what the agent would find.
  const ranked = useMemo(() => (text.trim() ? api.skills.search(text, folder) : null), [text, folder, api])
  return (
    <>
      <Group title="Installed" hint="Skills the agent can load by name, found by what they are for.">
        <Field testId="skill-search" label="Search skills" placeholder="Search skills, e.g. test my website" value={text} onChange={setText} />
      </Group>
      <Read of={found}>
        {rows => {
          if (rows.length === 0) return <Group><Empty>No skills found. Add a folder with a SKILL.md to ~/.viv/skills.</Empty></Group>
          if (ranked) return ranked.length === 0 ? <Group><Empty>No skill fits those words.</Empty></Group> : <SkillRanked rows={ranked} flips={flips} onFlip={flip} />
          return <SkillGroups rows={rows} flips={flips} onFlip={flip} />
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
