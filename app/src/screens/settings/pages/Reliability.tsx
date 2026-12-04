// Reliability: retrying, fallback models, limits, and how far commands may write.
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Line, Read, Section } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'

export function ReliabilityPage({ api }: PageProps) {
  const of = useResource(() => api.settings.reliability())
  const access = useResource(() => api.settings.fileAccess())
  const confirm = useConfirm()
  return (
    <>
      <Read of={of}>
        {page => (
          <>
            <Section title="When a model fails">
              <Line label="Retry by itself">
                <Switch testId="auto-retry" label="Retry" on={page.autoRetry} onChange={on => void of.run('Saving', () => api.settings.setAutoRetry(on))} />
              </Line>
              {page.fallbacks.map((model, index) => (
                <Line key={`${model.provider}/${model.id}`} label={`${model.provider}/${model.id}`}>
                  <PressButton testId={`remove-fallback-${index}`} kind="quiet" onPress={() => void of.run('Removing', () => api.settings.removeFallback(index))}>Remove</PressButton>
                </Line>
              ))}
              <Keep testId="fallback" label="Fallback model" placeholder="provider/model" action="Add" onKeep={text => (text.trim() ? of.run('Adding', () => api.settings.addFallback(text.trim())) : false)} />
            </Section>
            <Section title="Limits">
              {page.limits.map(limit => (
                <Line key={limit.id} label={limit.label} hint={`${limit.hint} (${limit.min} to ${limit.max} ${limit.unit}, default ${limit.default})`.trim()}>
                  <Keep key={limit.value} testId={`limit-${limit.id}`} width={100} label={limit.label} initial={String(limit.value)} action="Save" onKeep={text =>
                    void of.run('Saving', () => {
                      const value = Number(text.trim())
                      if (!Number.isInteger(value)) throw new Error('Write a whole number.')
                      return api.settings.setLimit(limit.id, value)
                    })} />
                </Line>
              ))}
            </Section>
          </>
        )}
      </Read>
      <Read of={access}>
        {files => (
          <Section title="File access" hint={files.overridden ? 'An environment variable or flag is deciding this now.' : undefined}>
            {files.modes.map(mode => {
              const set = () => void access.run('Saving', () => api.settings.setDefaultSandbox(mode.id))
              return (
                <Line key={mode.id} label={mode.label} hint={mode.hint}>
                  {files.current === mode.id ? (
                    <Text size="xs" tone="accent">In use</Text>
                  ) : (
                    <PressButton testId={`sandbox-${mode.id}`} onPress={() => (mode.needsOk ? confirm.ask({ title: `Use ${mode.label}?`, detail: mode.hint, yes: `Use ${mode.label}`, go: set }) : set())}>Use</PressButton>
                  )}
                </Line>
              )
            })}
          </Section>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
