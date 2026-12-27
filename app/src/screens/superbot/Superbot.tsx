// The Superbot page: its mark and how it stands, its tabs, and the one that is open.
import { useState, type ReactNode } from 'react'
import { superbot, type SuperbotCalls, type SuperbotPage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { fill } from '../../ui/layout'
import { Scroll } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { SuperbotMark } from '../../ui/superbotMark'
import { Text } from '../../ui/text'
import type { ThreadStore } from '../chat/store'
import { BotAppsTab } from './BotApps'
import { Known } from './Known'
import { Talks } from './Talks'
import { Activity, NeedsYou, waiting } from './Works'

/** How often the page is looked at again while it shows. */
const LOOK_EVERY = 3000

export type SuperbotTab = 'chat' | 'activity' | 'needs' | 'memory' | 'apps'

export interface SuperbotProps {
  calls?: SuperbotCalls
  /** An open thread's state, by its id. */
  thread: (id: string) => ThreadStore | null
  /** Shows a thread of this computer's in the window. */
  onOpenThread: (id: string) => void
  onSettings?: () => void
  tab?: SuperbotTab
}

/** One line on how it stands: what waits for the person comes before what is going on. */
export function standing({ works, key }: Pick<SuperbotPage, 'works' | 'key'>): string {
  if (!key.ready) return 'Has no key to think with yet'
  const asks = waiting(works).length
  if (asks) return asks === 1 ? 'One thing needs you' : `${asks} things need you`
  const going = works.filter(work => work.state === 'running' || work.state === 'queued')
  if (going.length > 1) return `Working on ${going.length} things`
  if (going[0]) return `Working on “${going[0].title}”`
  return 'The same one as on your phone'
}

export function Superbot({ calls = superbot, thread, onOpenThread, onSettings, tab: first = 'chat' }: SuperbotProps) {
  const [tab, setTab] = useState<SuperbotTab>(first)
  const of = useResource(() => calls.page(), '', LOOK_EVERY, 'superbot')
  const page = of.data
  const needs = page ? waiting(page.works).length : 0
  const tabs = [
    { id: 'chat', label: 'Chat' },
    { id: 'activity', label: 'Activity' },
    { id: 'needs', label: needs ? `Needs you (${needs})` : 'Needs you' },
    { id: 'memory', label: 'Memory' },
    { id: 'apps', label: 'Apps' },
  ] as const
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      {/* Its words start over the conversations', and the tabs over what is open beside them. */}
      <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, paddingTop: 14, paddingBottom: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 10, width: '100%', paddingLeft: 22, paddingRight: 16 }}>
          <SuperbotMark size={34} />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 1, width: 190, minWidth: 0 }}>
            <Text testId="page-title" size="base" weight={600}>Superbot</Text>
            <Text testId="superbot-standing" size="xs" tone="subtle" oneLine>{page ? (page.problem ?? standing(page)) : 'Reading…'}</Text>
          </div>
          {page && !page.blocked && <Choice testId="superbot" options={tabs} value={tab} onPick={setTab} />}
        </div>
      </div>
      {!page ? (
        of.problem && <Stop title="Superbot could not be opened" detail={of.problem} action={<PressButton testId="superbot-again" onPress={() => void of.reload()}>Try again</PressButton>} />
      ) : page.blocked === 'signedOut' ? (
        <Stop title="Sign in to meet your Superbot" detail="It lives in your account, so your phone and this computer share its conversations and memory." action={<PressButton testId="superbot-sign-in" kind="primary" onPress={() => onSettings?.()}>Open account settings</PressButton>} />
      ) : page.blocked === 'syncOff' ? (
        <Stop
          title="Turn on sync to share Superbot"
          detail="Conversations and memory go to your account, so this computer and your phone have the same ones. You can turn it off in Settings."
          problem={of.problem}
          action={<PressButton testId="superbot-sync" kind="primary" onPress={() => void of.run('Turning on', () => calls.setSync(true))}>Turn on sync</PressButton>}
        />
      ) : tab === 'chat' ? (
        <Talks page={page} calls={calls} thread={thread} onSettings={onSettings} />
      ) : (
        <Scroll id={`superbot-${tab}`} span={8}>
          {of.problem && <Text testId="problem" tone="danger">{of.problem}</Text>}
          {tab === 'activity' && <Activity works={page.works} of={of} calls={calls} onOpen={onOpenThread} />}
          {tab === 'needs' && <NeedsYou works={page.works} of={of} calls={calls} onOpen={onOpenThread} />}
          {tab === 'memory' && <Known calls={calls} />}
          {tab === 'apps' && <BotAppsTab calls={calls} />}
        </Scroll>
      )}
    </div>
  )
}

/** The page when it cannot be used yet: why, and the one thing to do about it. */
export function Stop({ title, detail, action, problem }: { title: string; detail: string; action: ReactNode; problem?: string | null }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', ...fill, padding: 24, paddingBottom: 96 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: '100%', maxWidth: 420 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <Text size="lg" weight={600}>{title}</Text>
          <Text tone="muted">{detail}</Text>
        </div>
        {problem && <Text testId="problem" tone="danger">{problem}</Text>}
        <div style={{ display: 'flex', flexDirection: 'row' }}>{action}</div>
      </div>
    </div>
  )
}
