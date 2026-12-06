// The folder's dev server, started and stopped, and what the app has logged.
import type { devServer, performanceLog } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Line, Read, Scroll, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'

export function RunPanel({ folder, server, log }: { folder: string; server: typeof devServer; log: typeof performanceLog }) {
  const dev = useResource(() => server.state(folder), folder, 1000)
  const logged = useResource(() => log.lines(), '', 2000)
  return (
    <Scroll padding={10}>
      <Read of={dev}>
        {state => (
          <Section title="Dev server">
            {state ? (
              <Line label={state.command} hint={state.state === 'running' ? state.url : state.state === 'crashed' ? state.error : state.state}>
                <PressButton testId="dev-toggle" onPress={() => void dev.run('Working', () => server.toggle(folder))}>{state.state === 'running' || state.state === 'starting' ? 'Stop' : 'Start'}</PressButton>
              </Line>
            ) : (
              <Text tone="subtle">This folder has no dev server to start.</Text>
            )}
          </Section>
        )}
      </Read>
      <Read of={logged}>
        {lines => (
          <Section title="App log">
            {lines.length === 0 && <Text tone="subtle">Nothing logged.</Text>}
            {lines.slice(-100).map((line, at) => <Text key={at} size="xs" tone="muted">{`${line.time} ${line.category} ${line.text}`}</Text>)}
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="log-clear" kind="quiet" onPress={() => void logged.run('Clearing', () => log.clear())}>Clear</PressButton>
            </div>
          </Section>
        )}
      </Read>
    </Scroll>
  )
}
