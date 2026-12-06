// Apps and MCP servers the agent can use. The apps read like a marketplace: a search, a row of categories with how
// many each holds, and a grid of cards with each app's own mark; pressing a card opens it to connect or disconnect.
import { memo, useCallback, useMemo, useState } from 'react'
import { Button } from '@gpuix/react'
import type { ConnectionApp } from '../../../bridge'
import { AppTile } from '../../../ui/brand'
import { PressButton } from '../../../ui/button'
import { Keep, useConfirm } from '../../../ui/controls'
import { Box, BoxButtons } from '../../../ui/dialog'
import { Field } from '../../../ui/field'
import { Read } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section, TINT } from '../List'

/** Cards drawn at first, and added by each Show more: drawing the whole catalog at once makes the page slow to open. */
const PAGE = 24

/** One card of the grid. The button lies over the card and holds nothing: a drawn mark under the pointer would take
 * the press for itself. */
function CardView({ app, onOpen }: { app: ConnectionApp; onOpen: (id: string) => void }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', gap: 10, width: '32.2%', minWidth: 0, minHeight: 156, padding: 16, borderRadius: radius.composer, backgroundColor: colors.surface1, hover: { backgroundColor: colors.surface2 } }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 8 }}>
        <AppTile id={app.id} name={app.name} size={40} />
        <div style={{ display: 'flex', flexGrow: 1 }} />
        {app.connected && (
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 5, height: 22, paddingLeft: 8, paddingRight: 8, borderRadius: 4, backgroundColor: colors.surface2 }}>
            <div style={{ display: 'flex', width: 6, height: 6, borderRadius: 3, backgroundColor: colors.success }} />
            <Text size="xs" tone="muted">Connected</Text>
          </div>
        )}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
        <text style={{ color: colors.ink, fontSize: 14 * scale, fontWeight: 600 }}>{app.name}</text>
        <Text size="xs" tone="subtle">{app.category}</Text>
      </div>
      <text style={{ color: colors.inkMuted, fontSize: 12 * scale, lineHeight: 17 * scale }}>{app.description}</text>
      <Button
        testId={`app-${app.id}`}
        aria-label={app.name}
        onClick={() => onOpen(app.id)}
        style={{ display: 'flex', position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius.composer, cursor: 'pointer', focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      />
    </div>
  )
}
/** Memoized: with a stable `onOpen`, typing in the search redraws only the cards whose app changed in the list. */
const Card = memo(CardView)

/** The categories with how many apps each holds, and the apps the search and category leave, connected first. */
function browse(all: ConnectionApp[], category: string, wanted: string) {
  const counts = new Map<string, number>()
  for (const app of all) counts.set(app.category, (counts.get(app.category) ?? 0) + 1)
  const connected = all.filter(app => app.connected).length
  const filters = [['All', all.length], ...(connected ? [['Connected', connected]] : []), ...[...counts].sort(([a], [b]) => a.localeCompare(b))] as [string, number][]
  const words = wanted.trim().toLowerCase()
  const found = all
    .filter(app => category === 'All' || (category === 'Connected' ? app.connected : app.category === category))
    .filter(app => !words || `${app.name} ${app.category} ${app.description}`.toLowerCase().includes(words))
    // Connected apps first, then by name.
    .sort((a, b) => Number(b.connected) - Number(a.connected) || a.name.localeCompare(b.name))
  return { filters, found }
}

/** One app opened: what it is, what it needs, and connecting or disconnecting it. */
function Opened({ api, app, of, ask, onClose }: { api: PageProps['api']; app: ConnectionApp; of: Resource<unknown>; ask: ReturnType<typeof useConfirm>['ask']; onClose: () => void }) {
  const { colors, scale } = useLook()
  const [typed, setTyped] = useState<Record<string, string>>({})
  const secret = app.fields.find(field => field.secret)
  const plain = app.fields.filter(field => field !== secret)
  const connect = (fields: Record<string, string>) => of.run(`Connecting ${app.name}`, async () => void (await api.connections.connect(app.id, fields)))
  return (
    <Box testId="app-box" width={480} title={app.connected ? 'Connected' : 'Connect an app'} onClose={onClose}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 14 }}>
        <AppTile id={app.id} name={app.name} size={56} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
          <text style={{ color: colors.ink, fontSize: 18 * scale, fontWeight: 700 }}>{app.name}</text>
          <Text size="xs" tone="subtle">{app.connected ? app.account ?? 'Connected' : `${app.category} · ${app.domain}`}</Text>
        </div>
      </div>
      <Text tone="muted">{app.description}</Text>
      {!app.connected && plain.map(field => <Field key={field.key} testId={`field-${app.id}-${field.key}`} label={field.label} placeholder={field.placeholder || field.label} value={typed[field.key] ?? ''} onChange={value => setTyped({ ...typed, [field.key]: value })} />)}
      {!app.connected && secret && <Secret testId={`secret-${app.id}`} label={secret.label} action="Connect" onKeep={value => connect({ ...typed, [secret.key]: value })} />}
      {!app.connected && app.help && app.fields.length > 0 && <Text size="xs" tone="subtle">{`${app.help} ${app.helpUrl}`}</Text>}
      {of.busy && <Text size="xs" tone="subtle">{`${of.busy}…`}</Text>}
      {of.problem && <Text tone="danger">{of.problem}</Text>}
      <BoxButtons>
        {of.busy?.startsWith('Connecting') && <PressButton testId="cancel-connect" kind="quiet" onPress={() => void api.connections.cancel()}>Cancel the sign-in</PressButton>}
        {app.connected ? (
          <PressButton testId={`disconnect-${app.id}`} kind="quiet" onPress={() => ask({ title: `Disconnect ${app.name}?`, detail: 'Its saved sign-in is deleted.', yes: 'Disconnect', go: () => void of.run('Disconnecting', () => api.connections.disconnect(app.id)) })}>Disconnect</PressButton>
        ) : (
          !secret && <PressButton testId={`connect-${app.id}`} kind="primary" onPress={() => void connect(typed)}>{app.auth === 'oauth' ? 'Sign in' : 'Connect'}</PressButton>
        )}
        <PressButton testId="app-box-close" onPress={onClose}>Close</PressButton>
      </BoxButtons>
    </Box>
  )
}

export function ConnectionsPage({ api }: PageProps) {
  const apps = useResource(() => api.connections.apps())
  const servers = useResource(() => api.connections.servers())
  const confirm = useConfirm()
  const [wanted, setWanted] = useState('')
  const [category, setCategory] = useState('All')
  const [limit, setLimit] = useState(PAGE)
  const [opened, setOpened] = useState<string | null>(null)
  // Computed once per change of the list, the category or the search, not on every redraw of the page.
  const view = useMemo(() => (apps.data ? browse(apps.data, category, wanted) : null), [apps.data, category, wanted])
  const openApp = useCallback((id: string) => setOpened(id), [])
  const pick = (next: string) => {
    setCategory(next)
    setLimit(PAGE)
  }
  return (
    <Lists>
      <Read of={apps}>
        {all => {
          const { filters, found } = view ?? { filters: [] as [string, number][], found: [] as ConnectionApp[] }
          const open = all.find(app => app.id === opened)
          return (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flexShrink: 0 }}>
              <Field testId="app-search" label="Search apps" value={wanted} placeholder={`Search ${all.length} apps`} onChange={text => {
                setWanted(text)
                setLimit(PAGE)
              }} />
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6, flexShrink: 0 }}>
                {filters.map(([name, count]) => (
                  <PressButton key={name} testId={`category-${name}`} kind="quiet" selected={category === name} onPress={() => pick(name)}>{`${name}  ${count}`}</PressButton>
                ))}
              </div>
              {found.length === 0 && (
                <div style={{ display: 'flex', paddingLeft: 4 }}><Text tone="subtle">{all.length === 0 ? 'No apps to connect.' : 'No app by that name.'}</Text></div>
              )}
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 10, flexShrink: 0 }}>
                {found.slice(0, limit).map(app => <Card key={app.id} app={app} onOpen={openApp} />)}
              </div>
              {found.length > limit && (
                <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'center' }}>
                  <PressButton testId="apps-more" onPress={() => setLimit(limit + PAGE)}>{`Show ${Math.min(PAGE, found.length - limit)} more`}</PressButton>
                </div>
              )}
              {open && <Opened api={api} app={open} of={apps} ask={confirm.ask} onClose={() => setOpened(null)} />}
            </div>
          )
        }}
      </Read>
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
      {confirm.box}
    </Lists>
  )
}
