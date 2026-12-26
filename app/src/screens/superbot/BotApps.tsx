// The apps the bot can use, connected once for the phone and here, and whether it can search the web.
import { useEffect, useState } from 'react'
import { openAddress, type BotApp, type SuperbotCalls } from '../../bridge'
import { AppTile } from '../../ui/brand'
import { PressButton } from '../../ui/button'
import { useConfirm } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { Item, Section } from '../settings/List'

/** How long typing rests before the service is asked. */
const REST = 250
/** While someone signs in to an app in the browser, the list is looked at again this often. */
const LOOK_EVERY = 5000

export function BotAppsTab({ calls, browse = openAddress }: { calls: SuperbotCalls; browse?: (address: string) => void }) {
  const [typed, setTyped] = useState('')
  const [query, setQuery] = useState('')
  useEffect(() => {
    const rest = setTimeout(() => setQuery(typed.trim()), REST)
    return () => clearTimeout(rest)
  }, [typed])
  const of = useResource(() => calls.apps(query), query, LOOK_EVERY, 'superbot-apps')
  const confirm = useConfirm()
  const row = (app: BotApp) => (
    <Item key={app.id} mark={<AppTile id={app.id} name={app.name} size={26} />} title={app.name} detail={app.connected ? (app.account ?? 'Connected') : undefined} end={
      app.connected ? (
        <PressButton testId={`app-off-${app.id}`} kind="quiet" label={`Disconnect ${app.name}`} onPress={() => confirm.ask({ title: `Disconnect ${app.name}?`, detail: 'Superbot can no longer use it, here or on your phone.', yes: 'Disconnect', go: () => void of.run('Disconnecting', () => calls.disconnect(app.id)) })}>Disconnect</PressButton>
      ) : (
        <PressButton testId={`app-on-${app.id}`} label={`Connect ${app.name}`} onPress={() => void of.run('Opening your browser', async () => browse(await calls.connect(app.id)))}>Connect</PressButton>
      )
    } />
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
      <Field testId="app-search" label="Search apps" placeholder="Search apps, like Gmail or Notion" value={typed} onChange={setTyped} />
      <Read of={of}>
        {({ apps, web, problem }) => {
          const on = apps.filter(app => app.connected)
          const off = apps.filter(app => !app.connected)
          return (
            <>
              {problem && <Text tone="muted">{problem}</Text>}
              {!query && <Section title="Built in"><Item icon="search" title="Web search" detail={web.ready ? 'Looks things up and says where it found them' : (web.why ?? 'Not available right now')} /></Section>}
              {on.length > 0 && <Section title="Connected">{on.map(row)}</Section>}
              {off.length > 0 && <Section title={query ? 'Found' : 'More apps'}>{off.map(row)}</Section>}
              {!apps.length && !problem && query && <Text tone="muted">{`No app is called “${query}”.`}</Text>}
            </>
          )
        }}
      </Read>
      {confirm.box}
    </div>
  )
}
