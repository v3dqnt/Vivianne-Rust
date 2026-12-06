// The Providers page from TypeScript. Nothing here asks the key store: the run's home does not keep it apart.
import { expect, test } from 'bun:test'
import { providers } from './index'

test('a custom provider is saved without a key and its models change', async () => {
  expect(providers.formats().length).toBe(4)
  const id = await providers.saveCustom({ name: 'Acme', baseUrl: 'https://example.com/v1' })
  expect(id.startsWith('custom:openAiChat:')).toBe(true)
  await providers.addModel(id, 'small', 1000)
  await providers.addModel(id, 'big')
  await providers.removeModel(id, 'small')
  const saved = (await providers.custom()).find(p => p.id === id)!
  expect(saved.models).toEqual([{ id: 'big', contextWindow: 200000 }])
  expect(providers.saveCustom({ name: '', baseUrl: '' })).rejects.toThrow('name and a base URL')
})

test('routing switches are saved and unknown ones refused', async () => {
  await providers.setRoutingSwitch('enabled', true)
  await providers.setRoutingModel('quick')
  const routing = await providers.routing()
  expect(routing.enabled).toBe(true)
  expect(routing.slots.map(s => s.id)).toEqual(['quick', 'easy', 'medium', 'hard'])
  expect(providers.setRoutingModel('huge')).rejects.toThrow('no routing slot')
})
