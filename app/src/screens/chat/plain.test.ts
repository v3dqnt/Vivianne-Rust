import { expect, test } from 'bun:test'
import { plain } from './plain'

test('a reply is read as its words, without the marks around them', () => {
  expect(plain('## Done\n\nI changed **two** files, see [the plan](https://a.test).\n\n```rust\nlet x = 1;\n```')).toBe(
    'Done\n\nI changed two files, see the plan.\n\nlet x = 1;',
  )
  expect(plain('keep snake_case and 2 * 3')).toBe('keep snake_case and 2 * 3')
})
