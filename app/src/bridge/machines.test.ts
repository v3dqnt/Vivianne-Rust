// Other machines, from TypeScript, with none saved.
import { expect, test } from 'bun:test'
import { machines } from './index'

test('with no machines saved the list is empty and nothing can be sent', () => {
  expect(machines.list()).toEqual([])
  machines.onScreen(true)
  machines.onScreen(false)
  expect(() => machines.closePane('nobody', 'p')).toThrow('not connected')
  expect(() => machines.run('nobody', '/w', '  ')).toThrow('Write what to ask first')
})
