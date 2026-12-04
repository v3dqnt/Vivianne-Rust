// Working with a partner on one folder's project. What the partner wrote is plain text.
import { useEffect } from 'react'
import type { pairing, watchPairing } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Paired } from './Paired'
import { Unpaired } from './Unpaired'

export type PairCalls = ReturnType<typeof pairing>

export function Pair({ calls, watch, copy, onBack }: {
  calls: PairCalls
  watch: typeof watchPairing
  /** Puts text on the clipboard. */
  copy: (text: string) => Promise<void>
  onBack: () => void
}) {
  const { colors } = useLook()
  const of = useResource(() => calls.read())
  useEffect(() => void watch(() => void of.reload()), [watch, of.reload])
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, minHeight: 0, backgroundColor: colors.surface1, overflow: 'hidden' }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, height: 40, paddingLeft: 12, paddingRight: 12, gap: 8 }}>
        <PressButton testId="pair-back" kind="quiet" label="Back" onPress={onBack}>←</PressButton>
        <Text weight={600}>Pair</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0, overflowY: 'scroll', paddingLeft: 20, paddingRight: 20, paddingBottom: 16, gap: 12 }}>
        <Read of={of}>
          {page =>
            page.paired ? (
              <Paired
                page={page}
                connect={() => void of.run('Connecting', () => calls.connect())}
                disconnect={() => void of.run('Disconnecting', () => calls.disconnect())}
                dismiss={() => void of.run('Dismissing', () => calls.dismissNotes())}
                say={text => void of.run('Sending', () => calls.send(text))}
              />
            ) : (
              <Unpaired
                myCode={page.myCode}
                problem={page.problem}
                copy={text => void of.run('Copying', () => copy(text))}
                pair={(name, code, remote) => void of.run('Pairing', () => calls.pair(name, code, remote))}
              />
            )
          }
        </Read>
      </div>
    </div>
  )
}
