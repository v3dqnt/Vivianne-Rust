// A thread nothing has been said in yet: what to do here, the message box in the middle, and three ways to start.
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Text } from '../../ui/text'
import { radius, SECONDARY, useLook } from '../../ui/theme'

const STARTS = ['Summarise this project', 'Find and fix a bug', 'Write tests for a module']

export function Greeting({ project, title = 'What are we working on?', hint = `Ask about ${project}, or have the agent change something in it.` }: { project: string; title?: string; hint?: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, paddingLeft: 4, paddingRight: 4 }}>
      <Text size="title">{title}</Text>
      <Text size="base" tone="muted" second>{hint}</Text>
    </div>
  )
}

/** `fill` puts a starting point in the message box. */
export function Starts({ fill, starts = STARTS }: { fill: (text: string) => void; starts?: readonly string[] }): ReactNode {
  const look = useLook()
  const { colors, scale, dark } = look
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingLeft: 2, paddingRight: 2 }}>
      {starts.map((text, at) => (
        <Button
          key={text}
          testId={`start-${at}`}
          aria-label={text}
          onClick={() => fill(text)}
          style={{ display: 'flex', alignItems: 'center', height: 30, paddingLeft: 12, paddingRight: 12, borderRadius: radius.control, backgroundColor: colors.surface1, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
        >
          <text style={{ color: colors.inkMuted, fontFamily: SECONDARY, fontSize: 13 * scale, fontWeight: 500 }}>{text}</text>
        </Button>
      ))}
    </div>
  )
}
