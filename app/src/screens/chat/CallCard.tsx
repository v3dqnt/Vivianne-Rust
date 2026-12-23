// A live voice call kept in the thread: its length, its recording (which plays in the system's own player), the things
// the voice handed to the coding agent or changed, and what was said. The words are folded away until asked for.
import { useState } from 'react'
import type { CallRecord } from '../../bridge'
import { native } from '../../bridge/native'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Panel } from './Panel'

/** The lines shown before the rest are asked for. */
const SHOWN = 6

const TOOLS: Record<string, string> = {
  ask_vivianne: 'Asked',
  find_skill: 'Skills',
  use_skill: 'Skill',
  set_model: 'Model',
  set_mode: 'Mode',
  set_reasoning: 'Reasoning',
  set_teamwork: 'Teamwork',
  set_advisor: 'Advisor',
  change_council: 'Council',
  approve_plan: 'Plan',
  stop_vivianne: 'Stopped',
}

export const clock = (seconds: number) => {
  const whole = Math.max(0, Math.round(seconds))
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`
}

export function CallCard({ call }: { call: CallRecord }) {
  const { colors } = useLook()
  const [all, setAll] = useState(false)
  const shown = all ? call.lines : call.lines.slice(0, SHOWN)
  const audio = call.audio
  return (
    <Panel
      testId={`call-${call.id}`}
      icon="mic"
      label={`Live call${call.seconds > 0 ? ` · ${clock(call.seconds)}` : ''}`}
      aside={
        audio ? (
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId={`call-play-${call.id}`} onPress={() => native.openMedia(audio, false)}>Play</PressButton>
            <PressButton testId={`call-show-${call.id}`} kind="quiet" onPress={() => native.openMedia(audio, true)}>Show</PressButton>
          </div>
        ) : (
          <Text size="xs" tone="subtle">No recording</Text>
        )
      }
    >
      <Text size="xs" tone="subtle">{call.at} UTC</Text>
      {call.tasks.length > 0 && (
        <div testId={`call-tasks-${call.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.recess }}>
          {call.tasks.map((task, at) => (
            <div key={at} style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
              <Text size="sm" weight={500}>{`${TOOLS[task.name] ?? task.name}: ${task.summary}`}</Text>
              {task.result ? <Text size="xs" tone="muted">{task.result.length > 240 ? `${task.result.slice(0, 240)}…` : task.result}</Text> : null}
            </div>
          ))}
        </div>
      )}
      {call.lines.length > 0 && (
        <div testId={`call-lines-${call.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
          {shown.map((line, at) => (
            <Text key={at} size="sm" tone={line.who === 'you' ? 'ink' : 'muted'}>{`${line.who === 'you' ? 'You' : 'Vivianne'}: ${line.text}`}</Text>
          ))}
          {call.lines.length > SHOWN && (
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId={`call-more-${call.id}`} kind="quiet" onPress={() => setAll(!all)}>{all ? 'Show less' : `Show all ${call.lines.length} lines`}</PressButton>
            </div>
          )}
        </div>
      )}
    </Panel>
  )
}
