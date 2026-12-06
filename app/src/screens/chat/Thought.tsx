// The model's reasoning: its latest lines while it thinks, then one line that opens to all of it. A credential in it is
// never drawn.
import { Button } from '@gpuix/react'
import { shownMessage } from '../../bridge'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'

const LINES = 4
const CHARS = 400

const tail = (text: string) => [...text.split('\n').filter(line => line.trim()).slice(-LINES).join('\n')].slice(-CHARS).join('')

export function Thought({ text, index, live, open, store }: { text: string; index: number; live: boolean; open: boolean; store: ThreadStore }) {
  const { colors } = useLook()
  const masked = open || live ? shownMessage(text, false).copy : ''
  const said = open ? masked : live ? tail(masked) : null
  const name = live ? 'Thinking' : 'Reasoning'
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <Button
          testId={`thought-${index}`}
          aria-label={name}
          aria-expanded={open}
          onClick={() => store.unfold(`thought-${index}`)}
          style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, paddingLeft: 4, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface1 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
        >
          <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkMuted} size={13} />
          <Text size="xs" tone="muted">{name}</Text>
        </Button>
      </div>
      {said !== null && (
        <div style={{ display: 'flex', flexDirection: 'row', minWidth: 0, gap: 10, paddingLeft: 10 }}>
          <div style={{ display: 'flex', width: 1, flexShrink: 0, backgroundColor: colors.surface3 }} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
            <Text testId={`thought-said-${index}`} tone="muted">{said}</Text>
          </div>
        </div>
      )}
    </div>
  )
}
