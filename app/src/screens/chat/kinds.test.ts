import { expect, test } from 'bun:test'
import { markOf } from './kinds'

test('a call is marked by what it does, and an unknown one takes the host symbol', () => {
  expect(markOf('read', 'file_text')).toEqual({ kind: 'look', icon: 'file' })
  expect(markOf('edit', 'replace')).toEqual({ kind: 'change', icon: 'pencil' })
  expect(markOf('shell', 'terminal')).toEqual({ kind: 'run', icon: 'terminal' })
  expect(markOf('web_search', 'search')).toEqual({ kind: 'reach', icon: 'explore' })
  expect(markOf('remember', 'bot')).toEqual({ kind: 'reach', icon: 'bookOpen' })
  expect(markOf('zzz', 'network')).toEqual({ kind: 'look', icon: 'network' })
})
