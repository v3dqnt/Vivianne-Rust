// The optional pieces and updates. Neither can be done from here yet, and a press says so.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Line, Standing } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { UpdateStatus } from '../../../bridge/types/settings'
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

const mb = (bytes: number) => `${(bytes / 1_048_576).toFixed(1)} MB`

/** What the line under the version says, for each stage the update is in. */
function said(status: UpdateStatus): string {
  switch (status.state) {
    case 'checking': return 'Checking…'
    case 'current': return 'You have the latest version.'
    case 'available': return `Version ${status.latest} is available.`
    case 'downloading': return status.total > 0 ? `Downloading ${mb(status.downloaded)} of ${mb(status.total)}…` : `Downloading ${mb(status.downloaded)}…`
    case 'ready': return `Version ${status.latest} is downloaded and its signature checked.`
    case 'failed': return status.message
    default: return 'Not checked yet.'
  }
}

export function UpdatesPage({ api }: PageProps) {
  // Looked at again while the page shows, so a check or a download moves on the screen as it goes.
  const of = useResource(() => api.updates.status(), 'updates', 700)
  const status = of.data
  const working = status?.state === 'checking' || status?.state === 'downloading'
  return (
    <>
      <Standing of={of} />
      <Group>
        <Line label={`Vivianne ${status?.current || api.diagnostics.version()}`} hint={status ? said(status) : 'Reading…'}>
          {status?.state === 'available' ? (
            <PressButton testId="update-download" kind="primary" onPress={() => void of.run('Download', () => api.updates.download())}>Download</PressButton>
          ) : status?.state === 'ready' ? (
            <PressButton testId="update-install" kind="primary" onPress={() => void of.run('Install', () => api.updates.openInstaller())}>Open installer</PressButton>
          ) : (
            <PressButton testId="update-check" onPress={() => void of.run('Check', () => api.updates.check())}>{working ? 'Working…' : 'Check for updates'}</PressButton>
          )}
        </Line>
        {status?.state === 'ready' && <Text tone="muted">Opening the installer leaves Vivianne running. Close it first, then follow the installer.</Text>}
      </Group>
      <Group title="What's new" hint="What changed in the newest version.">
        {status?.notes ? <Text tone="muted">{status.notes}</Text> : <Empty>Release notes show here when an update is found.</Empty>}
      </Group>
    </>
  )
}
