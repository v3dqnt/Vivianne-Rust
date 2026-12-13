/** @jsxImportSource react */
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

test('an agent’s earlier sessions are listed, and one is imported', async () => {
  const asked: string[] = []
  const api = {
    ...backend,
    codingAgents: {
      ...backend.codingAgents,
      list: async () => [{ id: 'sample', name: 'Sample agent', description: '', launcher: 'sample', available: true, ready: true, signedIn: true, status: 'Ready' }],
      progress: () => null,
      autoImport: () => true,
      setAutoImport: (on: boolean) => void asked.push(`auto:${on}`),
      sessions: async () => [{ id: 's1', title: 'Fix the login', cwd: '/p', updatedAt: '2026-12-01T10:30:00Z' }],
      importSession: async (agent: string, session: { id: string }) => { asked.push(`${agent}:${session.id}`); return 'thread' },
    },
  }
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-'))} api={api} at="providers" />, 1100, 900)
  await screen.until(() => screen.there('sessions-sample'))
  await screen.press('auto-import')
  expect(asked.splice(0)).toEqual(['auto:false'])
  await screen.press('sessions-sample')
  await screen.until(() => screen.there('import-s1'))
  await screen.shows('Fix the login')
  await screen.press('import-s1')
  expect(asked).toEqual(['sample:s1'])
  screen.unmount()
}, 60_000)
