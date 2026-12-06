import { expect, test } from 'bun:test'
import type { Item, ToolSymbol } from '../../bridge'
import { blocks, summary } from './clusters'

const tool = (id: string, symbol: ToolSymbol, verb: string, failed = false): Item => ({
  kind: 'tool',
  value: { id, name: verb, args: {}, output: '', is_error: failed, details: null, header: { symbol, verb, target: id, chip: null }, body: null },
})
const thought: Item = { kind: 'thought', value: 'hm' }
const said: Item = { kind: 'assistant', value: 'ok' }

test('two or more calls and thoughts in a row are a cluster; one alone, and everything else, stands alone', () => {
  const items = [{ kind: 'user', value: 'q' } as Item, thought, tool('a', 'terminal', 'Ran'), thought, said, tool('b', 'terminal', 'Ran'), said, thought, tool('c', 'file', 'Read')]
  expect(blocks(items)).toEqual([
    { kind: 'one', index: 0 },
    { kind: 'cluster', indices: [1, 2, 3] },
    { kind: 'one', index: 4 },
    { kind: 'one', index: 5 },
    { kind: 'one', index: 6 },
    { kind: 'cluster', indices: [7, 8] },
  ])
})

test('a cluster says what it did and how much of it failed', () => {
  const items = [thought, tool('a', 'terminal', 'Ran'), tool('b', 'terminal', 'Ran', true), thought, tool('c', 'search', 'Searched'), tool('d', 'file_text', 'Read', true)]
  expect(summary(items)).toEqual({ text: 'Thought 2 times · Ran 2 commands · Searched 1 search · Read 1 file', failed: 2 })
  expect(summary([thought, tool('a', 'terminal', 'Ran')])).toEqual({ text: 'Thought · Ran 1 command', failed: 0 })
})
