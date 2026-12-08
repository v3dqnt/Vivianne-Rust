// What to do when a model call fails, one rule for each kind of failure: how often to try the same model again, how
// long to wait, and then where to go: stop, the fallback models, or models picked for that failure alone.
import { PressButton } from '../../../ui/button'
import { Choice, Keep } from '../../../ui/controls'
import { Stepper } from '../../../ui/dropdown'
import { Line } from '../../../ui/page'
import { Text } from '../../../ui/text'
import type { Reliability } from '../../../bridge'
import type { SettingsBackend } from '../backend'
import { Group } from '../Group'

type Rule = Reliability['rules'][number]
type Run = (what: string, work: () => Promise<void>) => unknown

const WHERE = [
  { id: 'fallbacks', label: 'Fallback models' },
  { id: 'models', label: 'These models' },
  { id: 'stop', label: 'Stop' },
] as const

/** What the rule does once its tries are used, said in a sentence. */
function summary(rule: Rule, fallbacks: number) {
  const tries = rule.retries === 0 ? 'It is not tried again' : `It is tried again up to ${rule.retries} ${rule.retries === 1 ? 'time' : 'times'}, waiting ${rule.wait}s and then twice as long each time`
  const then =
    rule.then === 'stop' ? 'then the run stops with the error.'
    : rule.then === 'models' ? (rule.models.length ? `then it goes to ${rule.models.map(model => `${model.provider}/${model.id}`).join(', then ')}.` : 'then the run stops: no model is chosen yet.')
    : fallbacks ? 'then it goes to the fallback models, in order.' : 'then the run stops: there are no fallback models.'
  return `${tries}, ${then}`
}

function RuleBox({ rule, fallbacks, api, run }: { rule: Rule; fallbacks: number; api: SettingsBackend; run: Run }) {
  const set = (next: Partial<Pick<Rule, 'retries' | 'wait' | 'then'>>) => {
    const merged = { retries: rule.retries, wait: rule.wait, then: rule.then, ...next }
    void run('Saving', () => api.settings.setFailureRule(rule.id, merged.retries, merged.wait, merged.then))
  }
  return (
    <Group title={rule.label} hint={rule.hint}>
      <Line label="Try again" hint="On the same model, before going anywhere else.">
        <Stepper testId={`rule-${rule.id}-retries`} label={`${rule.label}: tries`} value={rule.retries} min={0} max={rule.maxRetries} step={1} onChange={value => set({ retries: Math.round(value) })} />
      </Line>
      {rule.retries > 0 && (
        <Line label="Wait first" hint="Seconds before the first try again. Each next wait is twice as long.">
          <Stepper testId={`rule-${rule.id}-wait`} label={`${rule.label}: wait`} value={rule.wait} min={rule.minWait} max={rule.maxWait} step={1} onChange={value => set({ wait: Math.round(value) })} />
        </Line>
      )}
      <Line label="Then">
        <Choice testId={`rule-${rule.id}-then`} value={rule.then as (typeof WHERE)[number]['id']} options={WHERE} onPick={then => set({ then })} />
      </Line>
      {rule.then === 'models' && (
        <>
          {rule.models.length === 0 && <Text tone="muted">No model chosen. The run stops until you add one.</Text>}
          {rule.models.map((model, index) => (
            <Line key={`${model.provider}/${model.id}`} label={`${index + 1}. ${model.provider}/${model.id}`}>
              <PressButton testId={`rule-${rule.id}-remove-${index}`} kind="quiet" onPress={() => void run('Removing', () => api.settings.removeFailureRuleModel(rule.id, index))}>Remove</PressButton>
            </Line>
          ))}
          <Keep testId={`rule-${rule.id}-model`} label="Add a model" width={320} placeholder="provider/model, e.g. openai/gpt-5-nano" action="Add" onKeep={text => run('Adding', () => api.settings.addFailureRuleModel(rule.id, text.trim()))} />
        </>
      )}
      <Text size="xs" tone="subtle">{summary(rule, fallbacks)}</Text>
    </Group>
  )
}

/** The fallback models, and a rule for each kind of failure that says whether to try again, wait, and where to go. */
export function FailureRules({ page, api, run }: { page: Reliability; api: SettingsBackend; run: Run }) {
  return (
    <>
      <Group title="Fallback models" hint="Where a failing model goes when its rule says to use the fallback models. Tried in order.">
        {page.fallbacks.length === 0 && <Text tone="muted">No fallbacks. A failing model just fails.</Text>}
        {page.fallbacks.map((model, index) => (
          <Line key={`${model.provider}/${model.id}`} label={`${index + 1}. ${model.provider}/${model.id}`} hint="Takes it off the list.">
            <PressButton testId={`remove-fallback-${index}`} kind="quiet" onPress={() => void run('Removing', () => api.settings.removeFallback(index))}>Remove</PressButton>
          </Line>
        ))}
        <Keep testId="fallback" label="Fallback model" width={320} placeholder="provider/model, e.g. openai/gpt-5-nano" action="Add" onKeep={text => run('Adding', () => api.settings.addFallback(text.trim()))} />
        <Text size="xs" tone="subtle">Add a model to try next.</Text>
      </Group>
      <Group title="When a model fails" hint="Each kind of failure has its own rule. A run never spends more than five minutes on one model.">
        <Line label="Back to the defaults" hint="Three tries for a busy provider, a dropped connection, a timeout or no connection, none for the rest, then the fallback models.">
          <PressButton testId="rules-reset" kind="quiet" onPress={() => void run('Resetting', () => api.settings.resetFailureRules())}>Reset</PressButton>
        </Line>
      </Group>
      {page.rules.map(rule => <RuleBox key={rule.id} rule={rule} fallbacks={page.fallbacks.length} api={api} run={run} />)}
    </>
  )
}
