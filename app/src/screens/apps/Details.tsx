// What the person is told about an app: who it is and what it may do. Shown over a tile on a right click, and under
// the app's panel when it is open.
import type { ReactNode } from 'react'
import type { AppInfo } from '../../bridge/panels'
import { Text } from '../../ui/text'

const words = (list: string[]) => (list.length ? list.map(name => name.replaceAll('_', ' ')).join(', ') : 'nothing')

export const standing = (app: AppInfo) => (app.status === 'approved' ? 'Approved' : app.status === 'pending' ? 'Waiting for your approval' : 'Switched off')

function Row({ label, children }: { label: string; children: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
      <Text size="xs" tone="subtle">{label}</Text>
      <Text size="sm">{children}</Text>
    </div>
  )
}

export function Details({ app, children }: { app: AppInfo; children?: ReactNode }) {
  const asked = app.requested.filter(cap => !app.granted.includes(cap))
  return (
    <div testId={`app-details-${app.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 10, padding: 12, minWidth: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
        <Text size="base" weight={600}>{app.name}</Text>
        <Text size="xs" tone="subtle" mono>{`${app.id} · ${app.version}`}</Text>
      </div>
      <Row label="Standing">{standing(app)}</Row>
      <Row label="May">{words(app.granted)}</Row>
      {asked.length > 0 && <Row label="Asked for, not given">{words(asked)}</Row>}
      <Row label="Folders">{app.folders.length ? app.folders.join('\n') : 'none'}</Row>
      <Row label="Model use today">{`${app.spentToday.toLocaleString('en-US')} of ${app.dailyTokens.toLocaleString('en-US')} tokens`}</Row>
      {children}
    </div>
  )
}
