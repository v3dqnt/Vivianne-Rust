// Apps and MCP servers the agent can use.
import { useState } from 'react'
import type { ConnectionApp } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Read } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section, TINT } from '../List'

function App({ api, app, of, ask }: { api: PageProps['api']; app: ConnectionApp; of: Resource<unknown>; ask: ReturnType<typeof useConfirm>['ask'] }) {
  const [typed, setTyped] = useState<Record<string, string>>({})
  const secret = app.fields.find(field => field.secret)
  const plain = app.fields.filter(field => field !== secret)
  const connect = (fields: Record<string, string>) => of.run(`Connecting ${app.name}`, async () => void (await api.connections.connect(app.id, fields)))
  const asks = !app.connected && (plain.length > 0 || (app.help && app.fields.length > 0))
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
      <Item icon={app.connected ? 'ok' : 'network'} color={app.connected ? TINT.green : TINT.grey} title={app.name} detail={app.connected ? app.account ?? 'Connected' : app.description} end={
        app.connected ? (
          <PressButton testId={`disconnect-${app.id}`} kind="quiet" onPress={() => ask({ title: `Disconnect ${app.name}?`, detail: 'Its saved sign-in is deleted.', yes: 'Disconnect', go: () => void of.run('Disconnecting', () => api.connections.disconnect(app.id)) })}>Disconnect</PressButton>
        ) : secret ? (
          <Secret testId={`secret-${app.id}`} label={secret.label} action="Connect" onKeep={value => connect({ ...typed, [secret.key]: value })} />
        ) : (
          <PressButton testId={`connect-${app.id}`} onPress={() => void connect(typed)}>Connect</PressButton>
        )
      } />
      {asks && (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, paddingLeft: 52, paddingRight: 12, paddingBottom: 10 }}>
          {plain.map(field => <Field key={field.key} testId={`field-${app.id}-${field.key}`} label={field.label} placeholder={field.placeholder || field.label} value={typed[field.key] ?? ''} onChange={value => setTyped({ ...typed, [field.key]: value })} />)}
          {app.help && app.fields.length > 0 && <Text size="xs" tone="subtle">{`${app.help} ${app.helpUrl}`}</Text>}
        </div>
      )}
    </div>
  )
}

export function ConnectionsPage({ api }: PageProps) {
  const apps = useResource(() => api.connections.apps())
  const servers = useResource(() => api.connections.servers())
  const confirm = useConfirm()
  const [wanted, setWanted] = useState('')
  return (
    <Lists>
      <Read of={servers}>
        {list => (
          <Section title="MCP servers" note={list.length ? `${list.length} added` : 'Extra tools from servers you add'}>
            {list.map(server => (
              <Item key={server.name} icon="network" color={TINT.indigo} title={server.name} detail={`${server.kind} · ${server.detail} · ${server.tools} tools`} end={
                <PressButton testId={`remove-server-${server.name}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${server.name}?`, detail: 'Its tools go with it.', yes: 'Remove', go: () => void servers.run('Removing', () => api.connections.removeServer(server.name)) })}>Remove</PressButton>
              } />
            ))}
            <Pad>
              <Keep testId="mcp" width={556} label="MCP server" placeholder="A web address or a command" action="Add" onKeep={typed => (typed.trim() ? servers.run('Adding', async () => `Added with ${await api.connections.addServer(typed.trim())} tools.`) : false)} />
            </Pad>
          </Section>
        )}
      </Read>
      <Read of={apps}>
        {all => {
          const found = all.filter(app => `${app.name} ${app.category}`.toLowerCase().includes(wanted.trim().toLowerCase()))
          const connected = all.filter(app => app.connected).length
          return (
            <Section title="Apps" note={connected ? `${connected} connected` : 'Services the agent can sign in to'}>
              <Pad>
                <Field testId="app-search" label="Search apps" value={wanted} placeholder="Search apps" onChange={setWanted} />
                {apps.busy?.startsWith('Connecting') && (
                  <div style={{ display: 'flex', flexDirection: 'row' }}>
                    <PressButton testId="cancel-connect" onPress={() => void api.connections.cancel()}>Cancel the sign-in</PressButton>
                  </div>
                )}
                {found.length === 0 && <Text tone="subtle">{all.length === 0 ? 'No apps to connect.' : 'No app by that name.'}</Text>}
              </Pad>
              {found.slice(0, 40).map(app => <App key={app.id} api={api} app={app} of={apps} ask={confirm.ask} />)}
            </Section>
          )
        }}
      </Read>
      {confirm.box}
    </Lists>
  )
}
