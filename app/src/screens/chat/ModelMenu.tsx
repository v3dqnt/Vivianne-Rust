// Which model answers: the button names it; open, it is the app's one model picker (`ui/modelPanel`): a rail of
// providers and coding agents, their models, and the effort bar, with the way to Settings under the list.
import { useEffect, useMemo, useState } from 'react'
import { Button } from '@gpuix/react'
import { providers, type ModelChoice, type Thinking } from '../../bridge'
import { Switch } from '../../ui/controls'
import { Floating, useOpener } from '../../ui/floating'
import { Icon } from '../../ui/icon'
import { MenuButton } from '../../ui/menuButton'
import { ModelPanel, seatsFrom, type Effort } from '../../ui/modelPanel'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

const WIDTH = 440
/** The longest model name shown on the button before it is cut. */
const NAMED = 24
/** The seat a thread's coding agent takes in the rail. */
export const AGENT_SEAT = 'agent'

const LEVELS: Effort['levels'] = [
  { id: 'off', label: 'Off' },
  { id: 'low', label: 'Low' },
  { id: 'medium', label: 'Medium' },
  { id: 'high', label: 'High' },
]

const shortened = (name: string) => {
  const line = name.split(/\s+/).filter(Boolean).join(' ')
  const letters = [...line]
  return letters.length <= NAMED ? line : `${letters.slice(0, NAMED).join('').trimEnd()}…`
}

export function ModelMenu({ state, store, onSettings }: { state: ThreadState; store: ThreadStore; onSettings?: () => void }) {
  const open = state.picker !== null
  const opener = useOpener(open, next => (next ? store.openPicker() : store.closePicker()))
  const agent = state.agent
  const label = agent ? agent.label : (state.model ?? 'Model')
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'end', justifyContent: 'center', minWidth: 0, flexShrink: 1 }}>
      <MenuButton testId="model" label={shortened(label)} tip={agent ? "The agent's own model" : 'Model'} open={open} press={opener.press} />
      {open && (
        <Floating role="dialog" testId="model-list" side="top" align="end" width={WIDTH} padding={0} onEscape={store.closePicker} onOutside={opener.outside}>
          <Panel state={state} choices={state.picker!.choices} store={store} onSettings={onSettings} />
        </Floating>
      )}
    </div>
  )
}

function Panel({ state, choices, store, onSettings }: { state: ThreadState; choices: ModelChoice[]; store: ThreadStore; onSettings?: () => void }) {
  const { colors, scale } = useLook()
  const agent = state.agent
  const seats = useMemo(() => {
    const api = seatsFrom(choices)
    if (!agent) return api
    const mark = agent.label.toLowerCase().replace(/\s+/g, '-')
    return [{ id: AGENT_SEAT, name: agent.label, kind: 'agent' as const, mark, models: agent.models.map(model => ({ id: model.id, name: model.name })) }, ...api]
  }, [choices, agent])
  const provider = state.provider ?? choices.find(choice => choice.id === state.model)?.provider ?? null
  const chosen = agent ? { seat: AGENT_SEAT, model: agent.current } : provider ? { seat: provider, model: state.model } : null
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <ModelPanel
        seats={seats}
        chosen={chosen}
        onPick={(seat, id, sub) => {
          if (seat !== AGENT_SEAT) return store.selectModel(seat, id, sub)
          store.pickAgentModel(id)
          store.closePicker()
        }}
        effort={{ levels: LEVELS, value: state.thinking, onChange: level => store.setThinking(level as Thinking) }}
        onEscape={store.closePicker}
        empty={agent ? 'Send a message first: the agent lists its models when it starts' : 'No models found. Save a provider key in Settings.'}
        footer={
          <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
            <div style={{ height: 1, flexShrink: 0, backgroundColor: colors.hairline }} />
            <RoutingSwitch />
            <div style={{ display: 'flex', flexDirection: 'column', padding: 4 }}>
              <Button
                testId="manage-models"
                aria-label="Manage models in Settings"
                onClick={() => {
                  store.closePicker()
                  onSettings?.()
                }}
                style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, height: 30 * scale, paddingLeft: 11, paddingRight: 11, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
              >
                <Icon name="settings" color={colors.inkMuted} size={14 * scale} />
                <text style={{ color: colors.inkMuted, fontSize: 13 * scale }}>Manage models in Settings</text>
              </Button>
            </div>
          </div>
        }
      />
    </div>
  )
}

/** Routing on or off, here where the model is picked; how it routes is set in Settings, Providers. */
function RoutingSwitch() {
  const { colors, scale } = useLook()
  const [on, setOn] = useState<boolean | null>(null)
  useEffect(() => {
    let live = true
    void providers.routing().then(r => live && setOn(r.enabled), () => live && setOn(null))
    return () => {
      live = false
    }
  }, [])
  if (on === null) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, paddingLeft: 15, paddingRight: 12, paddingTop: 8, paddingBottom: 4 }}>
      <Icon name="network" color={colors.inkMuted} size={14 * scale} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <text style={{ color: colors.ink, fontSize: 13 * scale }}>Routing</text>
        <text style={{ color: colors.inkSubtle, fontSize: 12 * scale }}>{on ? 'Each message goes to the model for it' : 'Every message uses the model picked here'}</text>
      </div>
      <Switch
        testId="composer-routing"
        label="Routing"
        on={on}
        onChange={next => {
          setOn(next)
          void providers.setRoutingSwitch('enabled', next).catch(() => setOn(!next))
        }}
      />
    </div>
  )
}
