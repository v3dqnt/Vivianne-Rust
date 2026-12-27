// The conversations with the bot, newest first, beside the one that is open.
import { useEffect, useRef, useState } from 'react'
import type { Hand, SuperbotCalls, SuperbotPage, Talk } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { useFit } from '../../ui/code'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { Menu } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { words } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Chat } from '../chat/Chat'
import type { ThreadStore } from '../chat/store'
import { ago } from '../settings/pages/Devices'
import { HandBar } from './HandBar'
import { Stop } from './Superbot'

const STARTS = ['What needs me today?', 'Summarise my unread mail', 'Hand a fix to a coding agent'] as const

export function Talks({ page, calls, thread, onSettings }: { page: SuperbotPage; calls: SuperbotCalls; thread: (id: string) => ThreadStore | null; onSettings?: () => void }) {
  const { colors } = useLook()
  const { narrow } = useFit()
  /** The conversation that is picked: `null` for a new one. */
  const [picked, setPicked] = useState<string | null>(null)
  const [open, setOpen] = useState<{ thread: string; store: ThreadStore } | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const [hand, setHand] = useState<Hand>({})
  const asked = useRef(0)

  const show = (id: string | null) => {
    const mine = ++asked.current
    setPicked(id)
    setProblem(null)
    calls.open(id).then(
      opened => {
        if (mine !== asked.current) return
        const store = thread(opened)
        if (!store) return setProblem('This conversation could not be opened.')
        setOpen({ thread: opened, store })
        setHand({})
      },
      error => mine === asked.current && setProblem(words(error)),
    )
  }
  const { ready } = page.key
  useEffect(() => {
    if (ready) show(null)
    return () => void asked.current++
  }, [ready])

  if (!page.key.ready) return <Stop title="Superbot needs a key" detail={page.key.why} action={<PressButton testId="superbot-key" kind="primary" onPress={() => onSettings?.()}>Open settings</PressButton>} />

  const decide = (next: Hand) => {
    if (!open) return
    const before = hand
    setHand(next)
    calls.setHand(open.thread, next).catch(error => {
      setHand(before)
      setProblem(words(error))
    })
  }
  const talk = page.conversations.find(one => one.id === picked)
  return (
    <div style={{ display: 'flex', flexDirection: narrow ? 'column' : 'row', ...fill }}>
      {narrow ? (
        <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, paddingLeft: 16, paddingRight: 16 }}>
          <Menu
            shrink
            entries={[{ id: 'talk-new', label: 'New conversation', checked: picked === null, onPress: () => show(null) }, ...page.conversations.map(one => ({ id: `talk-${one.id}`, label: one.title, checked: one.id === picked, onPress: () => show(one.id) }))]}
            trigger={(press, on) => <MenuButton testId="talks" icon="chatBubble" label={talk?.title ?? 'New conversation'} open={on} press={press} />}
          />
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', width: 248, flexShrink: 0, paddingLeft: 16, paddingRight: 8, paddingBottom: 12 }}>
          <Row testId="talk-new" label="New conversation" selected={picked === null} onPress={() => show(null)}>
            <Icon name="newChat" color={picked === null ? colors.ink : colors.inkMuted} />
            <Text tone={picked === null ? 'ink' : 'muted'}>New conversation</Text>
          </Row>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minHeight: 0, marginTop: 8 }}>
            {page.conversations.length ? (
              <virtual-list estimatedItemHeight={47} style={{ width: '100%', ...fill, scrollbarColor: colors.hairlineStrong }}>
                {page.conversations.map(one => (
                  <div key={one.id} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingBottom: 1 }}>
                    <TalkRow talk={one} picked={one.id === picked} onPress={() => show(one.id)} />
                  </div>
                ))}
              </virtual-list>
            ) : (
              <div style={{ display: 'flex', paddingLeft: 8, paddingRight: 8 }}><Text size="xs" tone="subtle">Conversations from your phone show up here.</Text></div>
            )}
          </div>
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
        {problem && <div style={{ display: 'flex', paddingLeft: 32, paddingRight: 32, paddingBottom: 8 }}><Text testId="problem" tone="danger">{problem}</Text></div>}
        {open && (
          <Chat
            key={open.thread}
            store={open.store}
            onNewThread={() => show(null)}
            onSettings={onSettings}
            someone={{ name: 'Superbot', title: 'What should I take care of?', hint: 'I can use your apps, look things up, and hand work to your computers.', starts: STARTS, under: <HandBar page={page} hand={hand} onChange={decide} /> }}
          />
        )}
      </div>
    </div>
  )
}

function TalkRow({ talk, picked, onPress }: { talk: Talk; picked: boolean; onPress: () => void }) {
  const line = `${talk.running ? 'Answering now' : ago(talk.at)}${talk.from === 'phone' ? ', from your phone' : ''}`
  return (
    <Row testId={`talk-${talk.id}`} label={`${talk.title}. ${line}`} selected={picked} onPress={onPress}>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 1, flexGrow: 1, flexBasis: 0, minWidth: 0, height: 46 }}>
        <Text tone={picked ? 'ink' : 'muted'} oneLine>{talk.title}</Text>
        <Text size="xs" tone="subtle" oneLine>{line}</Text>
      </div>
    </Row>
  )
}
