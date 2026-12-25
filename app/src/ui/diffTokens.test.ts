import { expect, test } from 'bun:test'
import { changedSpan, marked, words } from './diffTokens'

test('a line of JSON is read into its keys, strings, numbers and marks', () => {
  expect(words('{"a":"x y",1:2}', 'json').map(word => `${word.kind}:${word.text}`)).toEqual(['punct:{', 'property:"a"', 'punct::', 'string:"x y"', 'punct:,', 'number:1', 'punct::', 'number:2', 'punct:}'])
})

test('code is read by its language, and a line with none is plain', () => {
  expect(words('let n = 1', 'rust').some(word => word.kind === 'keyword' && word.text === 'let')).toBe(true)
  expect(words('x // note', 'rust').at(-1)).toEqual({ text: '// note', kind: 'comment' })
  expect(words('let n = 1', undefined)).toEqual([{ text: 'let n = 1', kind: 'plain' }])
})

test('what changed inside a replaced line is what its start and its end do not share', () => {
  expect(changedSpan('width: 380px;', 'width: 400px;')).toEqual([7, 9])
  expect(changedSpan('same', 'same')).toEqual([4, 4])
})

test('the changed words are cut at their edges, and a space stays with the word before it', () => {
  const line = marked('const a = 380', 'typescript', [10, 13])
  expect(line.filter(word => word.changed).map(word => word.text)).toEqual(['380'])
  expect(line.every(word => !/^\s+$/.test(word.text))).toBe(true)
})
