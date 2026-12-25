// The agent's browser and computer use from TypeScript. Both stay off: nothing is started or downloaded.
import { expect, test } from 'bun:test'
import { agentBrowser, computerUse } from './index'

test('browser choices are saved while it is off', async () => {
  agentBrowser.setAuto(true)
  await agentBrowser.setAllowedDomains(' example.com ')
  agentBrowser.choose('Edge')
  const page = agentBrowser.read()
  expect([page.yours, page.chosen, page.connected]).toEqual([false, 'Edge', []])
  expect([page.enabled, page.auto, page.allowedDomains]).toEqual([false, true, 'example.com'])
  expect(agentBrowser.install('0.0.0')).rejects.toThrow('Find the latest release first')
})

test('computer use is off until switched on, and installs only what was found', async () => {
  computerUse.setAuto(true)
  await computerUse.setEnabled(false)
  expect([computerUse.read().enabled, computerUse.read().auto]).toEqual([false, true])
  computerUse.setShortcut('Ctrl+Alt+K')
  expect(computerUse.read().shortcut).toBe('Ctrl+Alt+K')
  expect(() => computerUse.setShortcut('Space')).toThrow('not a shortcut')
  computerUse.setShortcut('')
  expect(computerUse.read().shortcut).toBe('Ctrl+Space')
  expect(computerUse.install('0.0.0')).rejects.toThrow('Find the latest release first')
})
