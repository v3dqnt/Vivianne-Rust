// The optional pieces and updates. Neither can be done from here yet, and a press says so.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Line } from '../../../ui/page'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Empty, Group } from '../Group'

const COMPONENTS = [
  { id: 'camoufox', name: 'Browser engine (Camoufox)', size: '~300 MB', hint: 'for web browsing, previews, and search' },
  { id: 'docker', name: 'Docker Desktop', size: '~500 MB', hint: 'for running untrusted code in a sandbox' },
  { id: 'parakeet', name: 'Parakeet TDT 0.6B', size: '~628 MB', hint: "Viv Instant's most accurate voice model, on-device" },
]

export function ComponentsPage() {
  const [pressed, setPressed] = useState<string[]>([])
  return (
    <Group>
      {COMPONENTS.map(component => (
        <div key={component.id} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <Line label={component.name} hint={`${component.size}, ${component.hint}.`}>
            <PressButton testId={`component-${component.id}`} label={`Install ${component.name}`} onPress={() => setPressed(old => [...old, component.id])}>Install</PressButton>
          </Line>
          {pressed.includes(component.id) && <Text tone="muted">Installing from this page is not available yet.</Text>}
        </div>
      ))}
    </Group>
  )
}

export function UpdatesPage({ api }: PageProps) {
  const [checked, setChecked] = useState(false)
  return (
    <>
      <Group>
        <Line label={`Vivianne ${api.diagnostics.version()}`} hint={checked ? 'Checking for updates is not available yet.' : 'Not checked yet.'}>
          <PressButton testId="update-check" onPress={() => setChecked(true)}>Check for updates</PressButton>
        </Line>
      </Group>
      <Group title="What's new"><Empty>Release notes show here after an update.</Empty></Group>
    </>
  )
}
