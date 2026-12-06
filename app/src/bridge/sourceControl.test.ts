// Settings, Source control and Machines, from TypeScript. No tool is looked for or installed, no key store is asked and
// no machine is reached.
import { expect, test } from 'bun:test'
import { savedMachines, sourceControl } from './index'

test('source control settings are saved for all projects and a project can override them', () => {
  expect(sourceControl.page().followTemplates).toBe(true)
  sourceControl.setWriting('', 'plain')
  sourceControl.setReviewer('', { provider: 'p', model: 'm' })
  sourceControl.setSwitch('a-project', 'github', false)
  const own = sourceControl.page('a-project')
  expect(own.overrides && !own.github).toBe(true)
  expect(own.writing).toBe('plain')
  expect(own.reviewer).toEqual({ provider: 'p', model: 'm' })
  sourceControl.reset('a-project')
  expect(sourceControl.page('a-project').github).toBe(true)
  expect(() => sourceControl.setSwitch('', 'nothing' as never, true)).toThrow('no source control switch')
})

test('a machine address with a space is a problem, and a missing machine is refused', () => {
  expect(savedMachines.addressProblem('me@host')).toBeNull()
  expect(savedMachines.addressProblem('my box')).toContain('no spaces')
  expect(savedMachines.list()).toEqual([])
  expect(() => savedMachines.remove('nothing')).toThrow()
})
