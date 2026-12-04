// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { ToolItem } from '../../bridge'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** More than this is cut: a reply is not the place to page through a whole log. */
const SHOWN = 4000

export function Tool({ tool }: { tool: ToolItem }) {
  const { colors } = useLook()
  const [open, setOpen] = useState(false)
  const { verb, target, chip } = tool.header
  const state = tool.output === null ? 'Running…' : chip?.[0]
  const tone = tool.output !== null && chip?.[1] === 'bad' ? 'danger' : 'subtle'
  const output = tool.output ?? ''
  return (
    <div style={{ display: 'flex', flexDirection: 'column', borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.surface1 }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => setOpen(value => !value)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, paddingLeft: 10, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.surface, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
      >
        <Text tone="muted">{verb}</Text>
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
          <Clipped>{target}</Clipped>
        </div>
        {state && <Text size="xs" tone={tone}>{state}</Text>}
      </Button>
      {open && output !== '' && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 10, paddingRight: 10, paddingBottom: 10 }}>
          <div role="document" aria-label={output.slice(0, SHOWN)} style={{ display: 'flex', flexDirection: 'column', padding: 10, borderRadius: radius.control, backgroundColor: colors.recess }}>
            <code code={output.slice(0, SHOWN)} theme={{ text: colors.ink, codeText: colors.ink, fontMono: 'Consolas' }} />
            {output.length > SHOWN && <Text size="xs" tone="subtle">Cut here. The rest is in the thread.</Text>}
          </div>
        </div>
      )}
    </div>
  )
}
