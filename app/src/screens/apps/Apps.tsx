// The Apps page: a home that lists every micro-app, and one app opened from it. An app's panel is plain text, or a board
// of columns of cards whose buttons the person can press; the app collects the presses (`panel.actions`).
import { useEffect, useState } from 'react'
import { appList, appPanels, pressAppCard, type AppInfo, type AppPanel } from '../../bridge/panels'
import { IconButton } from '../../ui/button'
import { CodeLines } from '../../ui/code'
import { Appear } from '../../ui/motion'
import { Scroll, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import { AppIcon } from './AppIcon'
import { Board } from './Board'
import { Details, standing } from './Details'
import { Home, type Layout } from './Home'

/** How often the apps and their panels are read again. */
const EVERY_MS = 1500

export interface AppsProps {
  list?: () => Promise<AppInfo[]>
  read?: () => Promise<AppPanel[]>
  press?: (app: string, card: string, action: string) => Promise<void>
}

export function Apps({ list = appList, read = appPanels, press = pressAppCard }: AppsProps) {
  const [apps, setApps] = useState<AppInfo[] | null>(null)
  const [panels, setPanels] = useState<AppPanel[]>([])
  const [open, setOpen] = useState<string | null>(null)
  const [layout, setLayout] = useState<Layout>('tiles')
  const [problem, setProblem] = useState('')
  useEffect(() => {
    let live = true
    const again = () =>
      void Promise.all([list(), read()]).then(
        ([next, shown]) => live && (setApps(next), setPanels(shown)),
        () => live && setApps(current => current ?? []),
      )
    again()
    const timer = setInterval(again, EVERY_MS)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [list, read])
  const pressed = (app: string, card: string, action: string) =>
    void press(app, card, action).then(
      () => setProblem(''),
      error => setProblem(String(error?.message ?? error)),
    )
  const app = apps?.find(candidate => candidate.id === open)
  if (app) return <Opened app={app} panel={panels.find(panel => panel.app === app.id)} problem={problem} onPress={pressed} onBack={() => setOpen(null)} />
  if (apps && apps.length === 0) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6 }}>
        <Text testId="page-title" size="lg">No apps yet</Text>
        <Text tone="subtle">A micro-app that connects shows up here; approve it with `viv apps approve`.</Text>
      </div>
    )
  }
  return <Home apps={apps ?? []} layout={layout} onLayout={setLayout} onOpen={setOpen} />
}

/** One app, opened: it slides up and fades in from where its tile was. */
function Opened({ app, panel, problem, onPress, onBack }: { app: AppInfo; panel?: AppPanel; problem: string; onPress: (app: string, card: string, action: string) => void; onBack: () => void }) {
  return (
    <Appear as="box" from={14} style={{ flexGrow: 1 }}>
      <Scroll id={`app-${app.id}`}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
          <IconButton testId="apps-back" icon="back" label="Back to apps" onPress={onBack} />
          <AppIcon name={app.name} icon={app.icon} size={36} />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 1, minWidth: 0 }}>
            <Text testId="page-title" size="base" weight={600} oneLine>{panel?.title ?? app.name}</Text>
            <Text size="xs" tone="subtle" oneLine>{`${app.name} · ${standing(app)}`}</Text>
          </div>
        </div>
        {panel?.columns?.length ? (
          <Board app={app.id} columns={panel.columns} onPress={onPress} />
        ) : panel?.text ? (
          <Section>
            <CodeLines code={panel.text} />
          </Section>
        ) : (
          <Text tone="subtle">This app has nothing to show yet.</Text>
        )}
        {problem && <Text tone="danger">{problem}</Text>}
        <Section title="About this app">
          <Details app={app} />
        </Section>
      </Scroll>
    </Appear>
  )
}
