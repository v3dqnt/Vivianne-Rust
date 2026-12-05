// Skills, mods and the vault. Nothing is behind them yet: each shows what the old app showed.
import { useState } from 'react'
import { Field } from '../../../ui/field'
import { Text } from '../../../ui/text'
import { Group } from '../Group'

function Filter({ label, testId, initial = '' }: { label: string; testId: string; initial?: string }) {
  const [text, setText] = useState(initial)
  return <Field testId={testId} label={label} placeholder={label} value={text} onChange={setText} />
}

export function SkillsPage() {
  return (
    <>
      <Group title="Installed"><Filter testId="skill-search" label="Filter skills" /></Group>
      <Group title="Find more" hint="Skills shared by others. Installing copies a folder into your skills."><Filter testId="hub-query" label="Search the hub" /></Group>
    </>
  )
}

export function ModsPage() {
  return (
    <>
      <Group title="Mods"><div style={{ height: 4 }} /></Group>
      <Group title="Guides repository" hint="Where shared mods and guides are fetched from."><Filter testId="guides-repo" label="Guides repository" initial="https://github.com/v3dqnt/vivianne-guides" /></Group>
      <Group title="Made by Vivianne" hint="Tools the agent wrote for itself while working, with how often each ran."><Text tone="muted">None yet.</Text></Group>
    </>
  )
}

export function VaultPage() {
  return (
    <Group>
      <Text tone="muted">The agent asks for an entry by name and the value goes straight to where it is used. It never appears in a chat.</Text>
      <Text tone="muted">Nothing saved yet.</Text>
    </Group>
  )
}
