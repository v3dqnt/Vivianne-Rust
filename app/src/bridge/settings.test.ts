// Settings pages, from TypeScript, in the test run's own home.
import { expect, test } from 'bun:test'
import { settings } from './index'

test('reliability changes are saved and refused ones say why', async () => {
  // The whole run shares one home, so what is set here is put back for the screens drawn after.
  const before = settings.reliability()
  await settings.addFallback('openai/gpt-5-nano')
  await settings.addFallback('openai/gpt-5-nano')
  await settings.setLimit('maxActiveSubagents', 1_000_000)
  const page = settings.reliability()
  expect(page.fallbacks).toEqual([{ provider: 'openai', id: 'gpt-5-nano' }])
  const limit = page.limits.find(l => l.id === 'maxActiveSubagents')!
  expect(limit.value).toBe(limit.max)
  expect(settings.addFallback('nonsense')).rejects.toThrow('provider/model-id')
  expect(settings.setLimit('nothing', 1)).rejects.toThrow('no limit')
  await settings.removeFallback(0)
  expect(settings.reliability().fallbacks).toEqual([])

  await settings.setLimit('maxActiveSubagents', before.limits.find(l => l.id === 'maxActiveSubagents')!.value)
})

test('a rule for a kind of failure is saved with its models, held in range, and put back to the default', async () => {
  await settings.resetFailureRules()
  const ids = settings.reliability().rules.map(rule => rule.id)
  expect(ids).toEqual(['overloaded', 'connection_lost', 'timeout', 'no_connection', 'quota', 'key'])
  await settings.setFailureRule('timeout', 99, 0, 'models')
  await settings.addFailureRuleModel('timeout', 'openai/gpt-5-nano')
  await settings.addFailureRuleModel('timeout', 'openai/gpt-5-nano')
  const timeout = settings.reliability().rules.find(rule => rule.id === 'timeout')!
  expect([timeout.retries, timeout.wait, timeout.then]).toEqual([timeout.maxRetries, timeout.minWait, 'models'])
  expect(timeout.models).toEqual([{ provider: 'openai', id: 'gpt-5-nano' }])
  expect(settings.setFailureRule('nonsense', 1, 1, 'stop')).rejects.toThrow('no rule')
  expect(settings.setFailureRule('timeout', 1, 1, 'elsewhere')).rejects.toThrow('stop, fallbacks or models')
  expect(settings.addFailureRuleModel('timeout', 'nonsense')).rejects.toThrow('provider/model-id')
  await settings.removeFailureRuleModel('timeout', 0)
  expect(settings.reliability().rules.find(rule => rule.id === 'timeout')!.models).toEqual([])
  await settings.resetFailureRules()
  expect(settings.reliability().rules.find(rule => rule.id === 'timeout')!.then).toBe('fallbacks')
})

test('the old-conversation, learning, hivemind and tuning switches are saved and read back', async () => {
  // The whole run shares one home, so what is set here is put back for the screens drawn after.
  const before = settings.reliability()
  await settings.setArchiveOldThreads(!before.archiveOldThreads)
  await settings.setReflectOnUse(!before.reflectOnUse)
  await settings.setHivemind(true)
  await settings.setToolTuning(true)
  await settings.setHivemindModel('openai/gpt-5-nano')
  await settings.setToolTuningModel('openai/gpt-5-nano')
  const page = settings.reliability()
  expect(page.archiveOldThreads).toBe(!before.archiveOldThreads)
  expect(page.reflectOnUse).toBe(!before.reflectOnUse)
  expect(page.hivemind).toBe(true)
  expect(page.toolTuning).toBe(true)
  expect(page.hivemindModel).toBe('openai/gpt-5-nano')
  expect(page.tuningModel).toBe('openai/gpt-5-nano')
  expect(page.archived).toEqual([])
  expect(page.hivemindRecords).toBe(0)
  expect(settings.setHivemindModel('nonsense')).rejects.toThrow('provider/model-id')
  expect(settings.restoreArchivedThread('no-such-thread')).rejects.toThrow('no longer kept')

  await settings.setHivemindModel('')
  await settings.setToolTuningModel('')
  await settings.setArchiveOldThreads(before.archiveOldThreads)
  await settings.setReflectOnUse(before.reflectOnUse)
  await settings.setHivemind(before.hivemind)
  await settings.setToolTuning(before.toolTuning)
  expect(settings.reliability().hivemindModel).toBe('')
})

test('file access, appearance and layout are read back as set', async () => {
  // The whole run shares one home, so what is set here is put back for the screens drawn after.
  const before = { sandbox: settings.fileAccess().current, appearance: settings.appearance(), side: settings.layout().sidebarSide }
  await settings.setDefaultSandbox('read-only')
  expect(settings.fileAccess().current).toBe('read-only')
  expect(settings.fileAccess().modes.some(m => m.needsOk)).toBe(true)
  expect(settings.setDefaultSandbox('wide-open')).rejects.toThrow('no such file access mode')

  settings.setAppearance({ ...settings.appearance(), mode: 'light', scale: 1.2 })
  expect(settings.appearance().mode).toBe('light')

  settings.setSidebarSide('right')
  settings.setShortcut('chat.new', 'Ctrl+Alt+K')
  const page = settings.layout()
  expect(page.sidebarSide).toBe('right')
  expect(page.shortcuts.find(s => s.id === 'chat.new')!.keys).toBe('Ctrl+Alt+K')
  expect(() => settings.setShortcut('chat.new', 'Mod+B')).toThrow('already used')
  settings.resetShortcut('chat.new')

  await settings.setDefaultSandbox(before.sandbox)
  settings.setAppearance(before.appearance)
  settings.setSidebarSide(before.side)
})
