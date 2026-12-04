// Settings pages, from TypeScript, in the test run's own home.
import { expect, test } from 'bun:test'
import { settings } from './index'

test('reliability changes are saved and refused ones say why', async () => {
  await settings.setAutoRetry(false)
  await settings.addFallback('openai/gpt-5-nano')
  await settings.addFallback('openai/gpt-5-nano')
  await settings.setLimit('maxActiveSubagents', 1_000_000)
  const page = settings.reliability()
  expect(page.autoRetry).toBe(false)
  expect(page.fallbacks).toEqual([{ provider: 'openai', id: 'gpt-5-nano' }])
  const limit = page.limits.find(l => l.id === 'maxActiveSubagents')!
  expect(limit.value).toBe(limit.max)
  expect(settings.addFallback('nonsense')).rejects.toThrow('provider/model-id')
  expect(settings.setLimit('nothing', 1)).rejects.toThrow('no limit')
  await settings.removeFallback(0)
  expect(settings.reliability().fallbacks).toEqual([])
})

test('file access, appearance and layout are read back as set', async () => {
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
})
