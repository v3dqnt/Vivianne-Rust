// Settings, Automations, from TypeScript, in the test run's own home.
import { expect, test } from 'bun:test'
import { automations, tasks } from './index'

test('a task is written, paused and deleted', () => {
  expect(tasks.choices().repeats.length).toBe(7)
  const form = tasks.open()
  expect(() => tasks.savable(form)).toThrow()
  form.fields = { ...form.fields, title: 'Report', prompt: 'Say what changed.', repeat: 'daily' }
  const saved = tasks.save(form)
  expect(tasks.savable(saved)).toBe(false)
  const row = tasks.list('enabled', 'report').rows.find(r => r.id === saved.id)!
  tasks.setActive(row.id, false, row.updatedAt)
  expect(tasks.list('paused', '').rows.map(r => r.id)).toContain(row.id)
  tasks.delete(row.id)
  expect(tasks.list(undefined, 'report').rows).toEqual([])
})

test('automations are listed and a missing one is refused', () => {
  expect(automations.list()).toEqual([])
  expect(() => automations.setEnabled('nothing', true)).toThrow()
})
