import { expect, test } from 'bun:test'
import { blocks } from './blocks'

test('fenced code is set apart from the words around it, finished or not', () => {
  expect(blocks('One\n```ts\nconst a = 1\n```\nTwo\n~~~~\n```\nstill code')).toEqual([
    { kind: 'words', text: 'One' },
    { kind: 'code', text: 'const a = 1', lang: 'ts' },
    { kind: 'words', text: 'Two' },
    { kind: 'code', text: '```\nstill code' },
  ])
})

test('headings and tables are set apart from the paragraphs around them', () => {
  const reply = ['# Title', 'Intro line', 'more', '', '| a | b |', '| - | - |', '| 1 | 2 |', 'After', '## Next', '- item'].join('\n')
  expect(blocks(reply)).toEqual([
    { kind: 'heading', text: '# Title' },
    { kind: 'words', text: 'Intro line\nmore\n' },
    { kind: 'table', text: '| a | b |\n| - | - |\n| 1 | 2 |' },
    { kind: 'words', text: 'After' },
    { kind: 'heading', text: '## Next' },
    { kind: 'list', text: '- item' },
  ])
})

test('a list runs through nested items and blank lines until a paragraph begins', () => {
  const reply = ['Intro', '- a', '  - b', '', '- c', '  carried on', 'Then words'].join('\n')
  expect(blocks(reply)).toEqual([
    { kind: 'words', text: 'Intro' },
    { kind: 'list', text: '- a\n  - b\n\n- c\n  carried on' },
    { kind: 'words', text: 'Then words' },
  ])
})
