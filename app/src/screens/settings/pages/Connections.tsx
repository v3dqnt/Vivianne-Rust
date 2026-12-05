// Apps and MCP servers the agent can use.
import { useState } from 'react'
import type { ConnectionApp } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Actions, Empty, Group } from '../Group'

function App({ api, app, of, ask }: { api: PageProps['api']; app: ConnectionApp; of: Resource<unknown>; ask: ReturnType<typeof useConfirm>['ask'] }) {
  const [typed, setTyped] = useState<Record<string, string>>({})
  const secret = app.fields.find(field => field.secret)
  const plain = app.fields.filter(field => field !== secret)
  const connect = (fields: Record<string, string>) => of.run(`Connecting ${app.name}`, async () => void (await api.connections.connect(app.id, fields)))
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      <Line label={app.name} hint={app.connected ? app.account ?? 'Connected' : app.description}>
        {app.connected ? (
          <PressButton testId={`disconnect-${app.id}`} onPress={() => ask({ title: `Disconnect ${app.name}?`, detail: 'Its saved sign-in is deleted.', yes: 'Disconnect', go: () => void of.run('Disconnecting', () => api.connections.disconnect(app.id)) })}>Disconnect</PressButton>
        ) : secret ? (
          <Secret testId={`secret-${app.id}`} label={secret.label} action="Connect" onKeep={value => connect({ ...typed, [secret.key]: value })} />
        ) : (
          <PressButton testId={`connect-${app.id}`} onPress={() => void connect(typed)}>Connect</PressButton>
        )}
      </Line>
      {!app.connected && plain.map(field => <Field key={field.key} testId={`field-${app.id}-${field.key}`} label={field.label} placeholder={field.placeholder || field.label} value={typed[field.key] ?? ''} onChange={value => setTyped({ ...typed, [field.key]: value })} />)}
      {!app.connected && app.help && app.fields.length > 0 && <Text size="xs" tone="subtle">{`${app.help} ${app.helpUrl}`}</Text>}
    </div>
  )
}

export function ConnectionsPage({ api }: PageProps) {
  const apps = useResource(() => api.connections.apps())
  const servers = useResource(() => api.connections.servers())
  const confirm = useConfirm()
  const [wanted, setWanted] = useState('')
  return (
    <>
      <Read of={servers}>
        {list => (
          <Group title="MCP servers">
            {list.length === 0 && <Empty>None added.</Empty>}
            {list.map(server => (
              <Line key={server.name} label={server.name} hint={`${server.kind} · ${server.detail} · ${server.tools} tools`}>
                <PressButton testId={`remove-server-${server.name}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${server.name}?`, detail: 'Its tools go with it.', yes: 'Remove', go: () => void servers.run('Removing', () => api.connections.removeServer(server.name)) })}>Remove</PressButton>
              </Line>
            ))}
            <Keep testId="mcp" width={360} label="MCP server" placeholder="An address or a command" action="Add" onKeep={typed => (typed.trim() ? servers.run('Adding', async () => `Added with ${await api.connections.addServer(typed.trim())} tools.`) : false)} />
          </Group>
        )}
      </Read>
      <Read of={apps}>
        {all => {
          const found = all.filter(app => `${app.name} ${app.category}`.toLowerCase().includes(wanted.trim().toLowerCase()))
          return (
            <Group title="Apps" hint="Services the agent can sign in to for you.">
              <Field testId="app-search" label="Search apps" value={wanted} placeholder="Search apps" onChange={setWanted} />
              {apps.busy?.startsWith('Connecting') && (
                <Actions>
                  <PressButton testId="cancel-connect" onPress={() => void api.connections.cancel()}>Cancel the sign-in</PressButton>
                </Actions>
              )}
              {found.length === 0 && <Empty>{all.length === 0 ? 'No apps to connect.' : 'No app by that name.'}</Empty>}
              {found.slice(0, 40).map(app => <App key={app.id} api={api} app={app} of={apps} ask={confirm.ask} />)}
            </Group>
          )
        }}
      </Read>
      {confirm.box}
    </>
  )
}
