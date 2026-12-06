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
