import { expect, test } from 'bun:test'
import { isItem, listOf, tableOf } from './listing'

test('a list reads its nesting, numbers, tasks and carried-on lines', () => {
  const items = listOf(['- a', '    - b', '        - c', '- d', '  more words', '3. third', '- [x] done', '- [ ] open'].join('\n'))
  expect(items.map(item => item.depth)).toEqual([0, 1, 2, 0, 0, 0, 0])
  expect(items[3]!.text).toBe('d more words')
  expect(items[4]).toMatchObject({ number: 3, text: 'third' })
  expect(items[5]).toMatchObject({ done: true, text: 'done' })
  expect(items[6]).toMatchObject({ done: false, text: 'open' })
})

test('only a marker followed by a space starts an item', () => {
  expect(isItem('- a')).toBe(true)
  expect(isItem('  12) a')).toBe(true)
  expect(isItem('-a')).toBe(false)
  expect(isItem('**bold**')).toBe(false)
})

test('a table reads its alignment and pads short rows', () => {
  const table = tableOf(['| Name | Qty | Note |', '| :-- | --: | :-: |', '| a | 1 |', '| b \\| c | 2 | x |'].join('\n'))
  expect(table!.align).toEqual(['left', 'right', 'center'])
  expect(table!.rows[0]).toEqual(['a', '1', ''])
  expect(table!.rows[1]![0]).toBe('b | c')
  expect(tableOf('| only a header |')).toBeNull()
})
