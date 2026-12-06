// A thread nothing has been said in yet: what to do here, the message box in the middle, and three ways to start.
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Text } from '../../ui/text'
import { paper, soft } from '../../ui/raised'
import { radius, SECONDARY, useLook } from '../../ui/theme'

const STARTS = ['Summarise this project', 'Find and fix a bug', 'Write tests for a module']

export function Greeting({ project }: { project: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, paddingLeft: 4, paddingRight: 4 }}>
      <Text size="title" weight={600}>What are we working on?</Text>
      <Text size="base" tone="muted" second>{`Ask about ${project}, or have the agent change something in it.`}</Text>
    </div>
  )
}

/** `fill` puts a starting point in the message box. */
export function Starts({ fill }: { fill: (text: string) => void }): ReactNode {
  const look = useLook()
  const { colors, scale, dark } = look
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingLeft: 2, paddingRight: 2 }}>
      {STARTS.map((text, at) => (
        <Button
          key={text}
          testId={`start-${at}`}
          aria-label={text}
          onClick={() => fill(text)}
          style={{ display: 'flex', alignItems: 'center', height: 30, paddingLeft: 12, paddingRight: 12, borderRadius: radius.control, backgroundColor: paper(look), boxShadow: soft(dark), cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
        >
          <text style={{ color: colors.inkMuted, fontFamily: SECONDARY, fontSize: 13 * scale, fontWeight: 500 }}>{text}</text>
        </Button>
      ))}
    </div>
  )
}
