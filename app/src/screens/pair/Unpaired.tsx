// Before a project is paired: what pairing is, your code to give, and the partner's to type in.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

const WHAT =
  'Two people, two machines, one project, each with their own agent. Each agent is told what the other did, the code is kept in step, and you can talk here. Nothing goes through a server.'

export function Unpaired({ myCode, problem, copy, pair }: {
  /** Null until the connection to the network is up. */
  myCode: string | null
  problem: string | null
  copy: (text: string) => void
  pair: (name: string, code: string, remote: string) => void
}) {
  const { colors, scale } = useLook()
  const [name, setName] = useState('')
  const [code, setCode] = useState('')
  const [remote, setRemote] = useState('')
  const go = () => pair(name.trim(), code.trim(), remote.trim())
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, maxWidth: 520, gap: 14 }}>
      <Text size="lg" weight={600}>Work on this project with a partner</Text>
      <Text tone="muted">{WHAT}</Text>
      <Text size="label" tone="subtle" weight={600}>Your pairing code</Text>
      {myCode ? (
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
            <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 13 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{myCode}</text>
          </div>
          <PressButton testId="pair-copy" onPress={() => copy(myCode)}>Copy</PressButton>
        </div>
      ) : (
        <Text tone="muted">Starting… (multiplayer needs a network connection)</Text>
      )}
      <Text tone="muted">Give this to your partner; they give you theirs.</Text>
      <Text size="label" tone="subtle" weight={600}>Pair this project</Text>
      <Field testId="pair-name" label="Your name" value={name} placeholder="Your name, as your partner sees it" onChange={setName} onSubmit={go} />
      <Field testId="pair-code" label="Partner's pairing code" value={code} placeholder="Your partner's pairing code" onChange={setCode} onSubmit={go} />
      <Field testId="pair-remote" label="Shared git remote" value={remote} placeholder="Shared git remote (optional)" onChange={setRemote} onSubmit={go} />
      {problem && <Text tone="danger">{problem}</Text>}
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId="pair" kind="primary" onPress={go}>Pair and connect</PressButton>
      </div>
    </div>
  )
}
