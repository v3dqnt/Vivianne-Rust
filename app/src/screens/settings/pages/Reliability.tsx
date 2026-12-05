// Reliability: retrying, fallback models, limits, and what new conversations may write.
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Stepper } from '../../../ui/dropdown'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'

export function ReliabilityPage({ api }: PageProps) {
  const of = useResource(() => api.settings.reliability())
  const access = useResource(() => api.settings.fileAccess())
  const confirm = useConfirm()
  return (
    <>
      <Read of={of}>
        {page => (
          <>
            <Group>
              <Line label="Retry temporary failures" hint="Try again, with a short wait, after a timeout or an overloaded provider.">
                <Switch testId="auto-retry" label="Retry temporary failures" on={page.autoRetry} onChange={on => void of.run('Saving', () => api.settings.setAutoRetry(on))} />
              </Line>
            </Group>
            <Group title="Fallback models" hint="If the selected model keeps failing, these are tried in order.">
              {page.fallbacks.length === 0 && <Text tone="muted">No fallbacks. A failing model just fails.</Text>}
              {page.fallbacks.map((model, index) => (
                <Line key={`${model.provider}/${model.id}`} label={`${index + 1}. ${model.provider}/${model.id}`}>
                  <PressButton testId={`remove-fallback-${index}`} kind="quiet" onPress={() => void of.run('Removing', () => api.settings.removeFallback(index))}>Remove</PressButton>
                </Line>
              ))}
              <Keep testId="fallback" label="Fallback model" width={320} placeholder="provider/model, e.g. openai/gpt-5-nano" action="Add" onKeep={text => of.run('Adding', () => api.settings.addFallback(text.trim()))} />
            </Group>
            <Group title="Limits">
              <Text tone="muted">Raise these with care: more runs more of your plan and your machine.</Text>
              {page.limits.map(limit => (
                <Line key={limit.id} label={limit.label} hint={`${limit.hint ? `${limit.hint} ` : ''}In ${limit.unit}. Default ${limit.default}.`}>
                  <Stepper testId={`limit-${limit.id}`} label={limit.label} value={limit.value} min={limit.min} max={limit.max} step={1} onChange={value => void of.run('Saving', () => api.settings.setLimit(limit.id, Math.round(value)))} />
                </Line>
              ))}
            </Group>
          </>
        )}
      </Read>
      <Read of={access}>
        {files => (
          <Group title="File access" hint="What commands and edits may write in new conversations. A project's own setting, or VIV_SANDBOX, wins over this one.">
            <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
              {files.modes.map(mode => {
                const set = () => void access.run('Saving', () => api.settings.setDefaultSandbox(mode.id))
                const on = files.current === mode.id
                const ask = () => confirm.ask({ title: 'Make Full access the default?', detail: 'New conversations could then write anywhere you can, outside the project too. Only use it when you trust the tasks to come.', yes: 'Enable Full access', go: set })
                return (
                  <PressButton key={mode.id} testId={`sandbox-${mode.id}`} kind={on ? 'primary' : 'quiet'} selected={on} onPress={() => void (on ? null : mode.needsOk ? ask() : set())}>{mode.label}</PressButton>
                )
              })}
            </div>
            <Text tone="muted">{files.modes.find(mode => mode.id === files.current)?.hint ?? ''}</Text>
            {files.overridden && <Text tone="muted">VIV_SANDBOX is set, so it is what new conversations get.</Text>}
          </Group>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
