// Settings, Connections, from TypeScript. No app is signed in to and no server is started.
import { expect, test } from 'bun:test'
import { connections } from './index'

test('apps are listed unconnected, and a missing server or app is refused', async () => {
  const apps = await connections.apps()
  expect(apps.length).toBeGreaterThan(0)
  expect(apps.every(a => !a.connected)).toBe(true)
  expect(await connections.servers()).toEqual([])
  expect(connections.addServer('  ')).rejects.toThrow('Type a web address')
  expect(connections.removeServer('nothing')).rejects.toThrow('no server')
  expect(connections.connect('nothing')).rejects.toThrow('unknown app')
})
