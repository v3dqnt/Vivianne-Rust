// Working with a partner on one folder's project. What the partner wrote is plain text.
import { useEffect, useState } from 'react'
import type { pairing, watchPairing } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Read, Scroll, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'

export type PairCalls = ReturnType<typeof pairing>

export function Pair({ calls, watch }: { calls: PairCalls; watch: typeof watchPairing }) {
  const of = useResource(() => calls.read())
  const [name, setName] = useState('')
  const [code, setCode] = useState('')
  const [remote, setRemote] = useState('')
  useEffect(() => void watch(() => void of.reload()), [watch, of.reload])
  return (
    <Scroll width={720}>
      <Text size="lg" weight={600}>Pair</Text>
      <Read of={of}>
        {page => (
          <>
            <Section title="Connection" hint={page.usage}>
              <Text tone={page.tone === 'bad' ? 'danger' : 'ink'}>{page.status}</Text>
              {page.myCode && <Text>{`Your code: ${page.myCode}`}</Text>}
              {page.lastSync && <Text size="xs" tone="subtle">{page.lastSync}</Text>}
              {page.problem && <Text tone="danger">{page.problem}</Text>}
              {page.paired && (
                <div style={{ display: 'flex', flexDirection: 'row' }}>
                  {page.connected ? (
                    <PressButton testId="disconnect" onPress={() => void of.run('Disconnecting', () => calls.disconnect())}>Disconnect</PressButton>
                  ) : (
                    <PressButton testId="connect" kind="primary" onPress={() => void of.run('Connecting', () => calls.connect())}>Connect</PressButton>
                  )}
                </div>
              )}
            </Section>
            {!page.paired && (
              <Section title="Pair with someone" hint="Swap codes with your partner, each in your own copy of the project.">
                <Field testId="pair-name" label="Your name" value={name} placeholder="Your name" onChange={setName} />
                <Field testId="pair-code" label="Partner's code" value={code} placeholder="Your partner's code" onChange={setCode} />
                <Field testId="pair-remote" label="Remote" value={remote} placeholder="Remote (optional)" onChange={setRemote} />
                <div style={{ display: 'flex', flexDirection: 'row' }}>
                  <PressButton testId="pair" kind="primary" onPress={() => void of.run('Pairing', () => calls.pair(name.trim(), code.trim(), remote.trim()))}>Pair</PressButton>
                </div>
              </Section>
            )}
            {page.notes.length > 0 && (
              <Section title="Notes">
                {page.notes.map((note, at) => <Text key={at}>{note}</Text>)}
                <div style={{ display: 'flex', flexDirection: 'row' }}>
                  <PressButton testId="dismiss-notes" kind="quiet" onPress={() => void of.run('Dismissing', () => calls.dismissNotes())}>Dismiss</PressButton>
                </div>
              </Section>
            )}
            {page.paired && (
              <Section title="Chat">
                {page.chat.length === 0 && <Text tone="subtle">Nothing said yet.</Text>}
                {page.chat.slice(-100).map((said, at) => <Text key={at}>{`${said.who}: ${said.text}`}</Text>)}
                <Keep testId="pair-say" label="Message" placeholder="Say something" action="Send" width={420} onKeep={text => (text.trim() ? of.run('Sending', () => calls.send(text.trim())) : false)} />
              </Section>
            )}
            {page.activity.length > 0 && (
              <Section title="Activity">
                {page.activity.slice(-50).map((line, at) => <Text key={at} size="xs" tone="muted">{line}</Text>)}
              </Section>
            )}
          </>
        )}
      </Read>
    </Scroll>
  )
}
