// Send to Vivianne: something from a page (a finding, a failed check, an issue, a line of a diff) becomes a message in
// a thread. The person reads the text and chooses the current thread or a new one; nothing is sent before the press.
import { useState, type ReactNode } from 'react'
import { PressButton } from './button'
import { Choice } from './controls'
import { Box, BoxButtons } from './dialog'
import { Text } from './text'
import { radius, useLook } from './theme'

/** Where a page can send: the thread last looked at (if any), or a new one. */
export interface Sender {
  /** The id of the thread last looked at, or none. */
  current: string | null
  /** Gives a thread the message. A new thread is made when `target` is `new`, and with `plan` it starts in plan mode. */
  to: (target: 'current' | 'new', text: string, plan?: boolean) => Promise<void>
}

/** What is about to be sent. */
export interface Outgoing {
  text: string
  /** What to say once it is delivered. */
  said: string
  /** A new thread for it starts in plan mode. */
  plan?: boolean
}

export type Target = 'current' | 'new'

/** The box's choice of thread: the current one when there is one, else a new one. */
export const defaultTarget = (sender: Pick<Sender, 'current'>): Target => (sender.current ? 'current' : 'new')

export function SendBox({ outgoing, sender, busy, problem, onTarget, target, onSend, onClose }: {
  outgoing: Outgoing
  sender: Pick<Sender, 'current'>
  busy: boolean
  problem: string | null
  target: Target
  onTarget: (target: Target) => void
  onSend: () => void
  onClose: () => void
}) {
  const { colors } = useLook()
  return (
    <Box testId="send-box" width={560} title="Send to Vivianne" onClose={onClose}>
      <Text size="xs" tone="subtle">This is what will be sent. Nothing leaves until you press Send.</Text>
      <div testId="send-text" style={{ display: 'flex', flexDirection: 'column', maxHeight: 240, overflowY: 'scroll', padding: 10, borderRadius: radius.control, backgroundColor: colors.recess, scrollbarColor: colors.hairlineStrong }}>
        <Text size="xs" mono>{outgoing.text}</Text>
      </div>
      {sender.current ? (
        <Choice testId="send-target" value={target} onPick={onTarget} options={[{ id: 'current', label: 'Current thread' }, { id: 'new', label: 'New thread' }]} />
      ) : (
        <Text size="xs" tone="subtle">No thread is open, so this goes to a new one.</Text>
      )}
      {problem && <Text testId="send-problem" tone="danger">{problem}</Text>}
      <BoxButtons>
        <PressButton testId="send-cancel" onPress={onClose}>Cancel</PressButton>
        <PressButton testId="send-go" kind="primary" onPress={onSend}>{busy ? 'Sending…' : 'Send'}</PressButton>
      </BoxButtons>
    </Box>
  )
}

/** What a page needs to send: `ask` opens the box with a message, `box` is drawn once on the page, `said` is what the
 * last send answered. */
export function useSend(sender: Sender | undefined): { ask: (outgoing: Outgoing, onSent?: () => void) => void; box: ReactNode; said: string | null } {
  const [outgoing, setOutgoing] = useState<Outgoing | null>(null)
  const [after, setAfter] = useState<{ run: () => void } | null>(null)
  const [target, setTarget] = useState<Target>('new')
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const available: Pick<Sender, 'current'> = sender ?? { current: null }
  const go = async () => {
    if (!outgoing || !sender || busy) return
    setBusy(true)
    setProblem(null)
    try {
      await sender.to(sender.current ? target : 'new', outgoing.text, outgoing.plan)
      setSaid(outgoing.said)
      setOutgoing(null)
      after?.run()
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error))
    } finally {
      setBusy(false)
    }
  }
  return {
    ask(next, onSent) {
      setAfter(onSent ? { run: onSent } : null)
      setTarget(defaultTarget(available))
      setProblem(null)
      setSaid(null)
      setOutgoing(next)
    },
    said,
    box: outgoing ? <SendBox outgoing={outgoing} sender={available} busy={busy} problem={problem} target={target} onTarget={setTarget} onSend={() => void go()} onClose={() => setOutgoing(null)} /> : null,
  }
}
