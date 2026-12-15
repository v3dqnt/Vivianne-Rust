// Multiplayer: working with someone else on one folder's project. What they wrote is plain text.
import { useEffect } from 'react'
import type { pairing, watchPairing } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Paired } from './Paired'
import { Unpaired } from './Unpaired'
import { People, type PeopleCalls } from './People'
import { fill } from '../../ui/layout'

export type PairCalls = ReturnType<typeof pairing>

export function Pair({ calls, watch, copy, onBack, link, people }: {
  calls: PairCalls
  watch: typeof watchPairing
  /** Puts text on the clipboard. */
  copy: (text: string) => Promise<void>
  onBack: () => void
  /** An invitation the page opens with, from a link the app was started by. */
  link?: string
  /** Friends and your shared projects; left out where there is no service. */
  people?: PeopleCalls
}) {
  const { colors } = useLook()
  const of = useResource(() => calls.read())
  useEffect(() => void watch(() => void of.reload()), [watch, of.reload])
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, backgroundColor: colors.surface1, overflow: 'hidden' }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, height: 40, paddingLeft: 12, paddingRight: 12, gap: 8 }}>
        <PressButton testId="pair-back" kind="quiet" label="Back" onPress={onBack}>←</PressButton>
        <Text weight={600}>Multiplayer</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', paddingLeft: 20, paddingRight: 20, paddingBottom: 16, gap: 12 }}>
        {people ? <People calls={people} /> : null}
        {people ? <Text size="label" tone="subtle" weight={600}>This folder</Text> : null}
        <Read of={of}>
          {page =>
            page.paired ? (
              <Paired
                page={page}
                connect={() => void of.run('Connecting', () => calls.connect())}
                disconnect={() => void of.run('Disconnecting', () => calls.disconnect())}
                dismiss={() => void of.run('Dismissing', () => calls.dismissNotes())}
                allowMerge={() => void of.run('Merging', () => calls.allowMerge())}
                say={text => void of.run('Sending', () => calls.send(text))}
              />
            ) : (
              <Unpaired
                page={page}
                opened={link}
                copy={text => void of.run('Copying', () => copy(text))}
                invite={name => void of.run('Making a link', () => calls.invite(name))}
                revoke={id => void of.run('Revoking', () => calls.revoke(id))}
                preview={calls.preview}
                join={(name, link) => void of.run('Joining', () => calls.join(name, link))}
                pair={(name, code, remote) => void of.run('Pairing', () => calls.pair(name, code, remote))}
              />
            )
          }
        </Read>
      </div>
    </div>
  )
}
