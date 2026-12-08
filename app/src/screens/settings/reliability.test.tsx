// Settings, Reliability: the old words, fallbacks, limits typed or stepped, and the question before full access.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

const limit = (id: number) => backend.settings.reliability().limits[id]!

test('fallbacks are numbered, limits are stepped or typed, and full access is asked about first', async () => {
  await backend.settings.setDefaultSandbox('workspace-write')
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-retry-'))} api={backend} at="reliability" />, 1100, 2400)
  for (const words of ['When a model fails', 'The model is overloaded', 'There is no connection', 'Where a failing model goes', 'No fallbacks. A failing model just fails.', 'Higher values use more of your plan and machine.', 'Default 120 seconds.', 'Where new conversations may write.']) await screen.shows(words)

  await screen.type('fallback', 'o n e')
  await screen.press('fallback-keep')
  await screen.shows('Write it as provider/model-id')
  await screen.type('fallback', ' / t w o')
  await screen.press('fallback-keep')
  await screen.shows('1. one/two')
  await screen.press('remove-fallback-0')
  await screen.shows('No fallbacks. A failing model just fails.')

  // A rule: more tries, then its own models in place of the fallbacks.
  await backend.settings.resetFailureRules()
  const rule = (id: string) => backend.settings.reliability().rules.find(r => r.id === id)!
  await screen.press('rule-timeout-retries-more')
  await screen.until(() => rule('timeout').retries === 4)
  await screen.shows('up to 4 times')
  await screen.press('rule-timeout-then-models')
  await screen.until(() => rule('timeout').then === 'models')
  await screen.shows('No model chosen')
  await screen.type('rule-timeout-model', 'a / b')
  await screen.press('rule-timeout-model-keep')
  await screen.shows('1. a/b')
  await screen.press('rule-timeout-then-stop')
  await screen.until(() => rule('timeout').then === 'stop')
  await backend.settings.resetFailureRules()

  const [shell, agents] = [limit(0), limit(1)]
  await screen.press(`limit-${agents.id}-more`)
  await screen.until(() => limit(1).value === agents.value + 1 && !screen.said().includes('Saving…'))
  await screen.press(`limit-${shell.id}`)
  screen.renderer.simulateKeystrokes('end backspace backspace backspace 9 0 enter')
  await screen.until(() => limit(0).value === 90)

  await screen.press('sandbox-danger-full-access')
  await screen.shows('Make Full access the default?')
  await screen.press('confirm-no')
  expect(backend.settings.fileAccess().current).toBe('workspace-write')
  await screen.press('sandbox-danger-full-access')
  await screen.press('confirm-yes')
  await screen.until(() => backend.settings.fileAccess().current === 'danger-full-access')
  await backend.settings.setDefaultSandbox('workspace-write')
  await backend.settings.setLimit(shell.id, shell.value)
  await backend.settings.setLimit(agents.id, agents.value)
  screen.unmount()
}, 120_000)
