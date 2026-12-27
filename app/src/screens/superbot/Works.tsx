// The work the bot handed over: what goes on and what ended, day by day (Activity), and what waits for the person
// (Needs you). A row says what, where, in which project and with which model; pressing it opens its thread.
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import type { SuperbotCalls, SuperbotPage, Work, WorkAsk } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { CodeLines } from '../../ui/code'
import { Icon } from '../../ui/icon'
import type { Resource } from '../../ui/resource'
import { Spinner } from '../../ui/spinner'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { ago } from '../settings/pages/Devices'
import { Section } from '../settings/List'

interface Props {
  works: Work[]
  of: Resource<SuperbotPage>
  calls: SuperbotCalls
  onOpen: (thread: string) => void
}

const going = (work: Work) => work.state === 'running' || work.state === 'queued'
/** What only the person can move on: a question first, then what ended and was not looked at. */
export const waiting = (works: Work[]) => [...works.filter(work => work.state === 'needsYou'), ...works.filter(work => work.fresh && !going(work) && work.state !== 'needsYou')]

const settled = (work: Work) => work.pull?.state === 'merged'

/** Where it went: the project, the machine, the model, and who sent it. */
export function routed(work: Work): string {
  const at = work.project ? `${work.project} on ${work.place}` : `On ${work.place}`
  const model = work.model && [work.model, work.thinking && `${work.thinking} thinking`].filter(Boolean).join(', ')
  return [at, model, work.from === 'phone' ? 'sent from your phone' : null].filter(Boolean).join(' · ')
}

export function stands(work: Work): string {
  if (settled(work)) return `Settled, #${work.pull!.number} merged`
  if (work.pull && work.state === 'done') return `Done, #${work.pull.number} ${work.pull.state}`
  return { queued: 'Waiting to start', running: 'Working', needsYou: 'Needs you', done: 'Done', failed: 'Did not work', stopped: 'Stopped' }[work.state]
}

/** What a day is called. */
export function dayOf(at: number, now = Date.now()): string {
  const start = (time: number) => new Date(time).setHours(0, 0, 0, 0)
  const days = Math.round((start(now) - start(at)) / 86_400_000)
  if (days <= 0) return 'Today'
  if (days === 1) return 'Yesterday'
  return new Date(at).toLocaleDateString('en', { weekday: 'long', day: 'numeric', month: 'long' })
}

export function Activity({ works, of, calls, onOpen }: Props) {
  const now = works.filter(work => going(work) || work.state === 'needsYou')
  const days = new Map<string, Work[]>()
  for (const work of works) {
    if (now.includes(work)) continue
    const day = dayOf(work.at)
    days.set(day, [...(days.get(day) ?? []), work])
  }
  if (!works.length) return <Nothing title="Nothing handed over yet">Ask Superbot for something bigger, here or on your phone. Where it went and how it ended shows up here.</Nothing>
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
      {now.length > 0 && <Section title="Going on">{now.map(work => <WorkRow key={work.id} work={work} onOpen={onOpen} end={<PressButton testId={`stop-${work.id}`} kind="quiet" label={`Stop ${work.title}`} onPress={() => void of.run('Stopping', () => calls.stop(work.id))}>Stop</PressButton>} />)}</Section>}
      {[...days].map(([day, list]) => <Section key={day} title={day}>{list.map(work => <WorkRow key={work.id} work={work} onOpen={onOpen} />)}</Section>)}
    </div>
  )
}

export function NeedsYou({ works, of, calls, onOpen }: Props) {
  const all = waiting(works)
  const asks = all.filter(work => work.state === 'needsYou')
  const over = all.filter(work => work.state !== 'needsYou')
  if (!all.length) return <Nothing title="Nothing needs you">When work stops on a question, or ends, it waits for you here and on your phone.</Nothing>
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
      {asks.length > 0 && (
        <Section title="Waiting for an answer">
          {asks.map(work => (
            <WorkRow key={work.id} work={work} onOpen={onOpen}>
              {work.ask && <Answer ask={work.ask} name={work.id} onSay={say => void of.run('Answering', () => calls.answer(work.id, work.ask!.id, say))} />}
            </WorkRow>
          ))}
        </Section>
      )}
      {over.length > 0 && (
        <Section title="Finished">
          {over.map(work => <WorkRow key={work.id} work={work} onOpen={onOpen} end={<IconButton testId={`settle-${work.id}`} icon="check" label={`Nothing more for ${work.title}`} onPress={() => void of.run('Saving', () => calls.settle(work.id))} />} />)}
        </Section>
      )}
    </div>
  )
}

function Nothing({ title, children }: { title: string; children: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxWidth: 460, paddingTop: 24 }}>
      <Text size="base" weight={600}>{title}</Text>
      <Text tone="muted">{children}</Text>
    </div>
  )
}

function Sign({ work }: { work: Work }) {
  const { colors } = useLook()
  if (work.state === 'running') return <Spinner color={colors.ink} />
  const [icon, color] = settled(work) ? (['reviews', colors.success] as const) : ({
    queued: ['refresh', colors.inkSubtle],
    needsYou: ['warning', colors.warning],
    done: ['ok', colors.success],
    failed: ['failed', colors.danger],
    stopped: ['stop', colors.inkSubtle],
  } as const)[work.state]
  return <Icon name={icon} color={color} size={16} />
}

function WorkRow({ work, onOpen, end, children }: { work: Work; onOpen: (thread: string) => void; end?: ReactNode; children?: ReactNode }) {
  const { colors } = useLook()
  const { thread } = work
  const words = (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, gap: 2 }}>
      <Text oneLine>{work.title}</Text>
      <Text size="xs" tone="muted" oneLine>{routed(work)}</Text>
      {work.said && <Text size="xs" tone="subtle">{work.said}</Text>}
    </div>
  )
  const shape = { display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 12, flexGrow: 1, flexBasis: 0, minWidth: 0, paddingLeft: 14, paddingRight: 10, paddingTop: 10, paddingBottom: 10, borderRadius: radius.surface } as const
  const sign = <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 18, height: 18, flexShrink: 0 }}><Sign work={work} /></div>
  const when = (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'end', gap: 2, flexShrink: 0 }}>
      <Text size="xs" tone="muted">{stands(work)}</Text>
      <Text size="xs" tone="subtle">{ago(work.at)}</Text>
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', paddingRight: end ? 10 : 4 }}>
        {thread ? (
          <Button testId={`work-${work.id}`} aria-label={`Open ${work.title}. ${stands(work)}`} onClick={() => onOpen(thread)} style={{ ...shape, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}>
            {sign}{words}{when}
          </Button>
        ) : (
          <div testId={`work-${work.id}`} style={shape}>{sign}{words}{when}</div>
        )}
        {end}
      </div>
      {children}
    </div>
  )
}

function Answer({ ask, name, onSay }: { ask: WorkAsk; name: string; onSay: (say: 'allow' | 'always' | 'refuse') => void }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, paddingLeft: 44, paddingRight: 14, paddingBottom: 14 }}>
      <Text>{ask.title}</Text>
      {ask.detail && <CodeLines code={ask.detail} />}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
        <PressButton testId={`allow-${name}`} kind="primary" onPress={() => onSay('allow')}>Allow once</PressButton>
        {ask.always && <PressButton testId={`always-${name}`} onPress={() => onSay('always')}>{`Allow ${ask.always} for this job`}</PressButton>}
        <PressButton testId={`refuse-${name}`} onPress={() => onSay('refuse')}>Refuse</PressButton>
      </div>
    </div>
  )
}
