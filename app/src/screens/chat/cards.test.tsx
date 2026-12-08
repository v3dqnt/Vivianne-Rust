// The cards a reply can hold, over a stand-in conversation. Reading the blocks is done in Rust.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const block = (kind: string, value: unknown) => ['```' + kind, JSON.stringify(value), '```'].join('\n')

async function reply(text: string) {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    900,
    1400,
  )
  store.apply([{ kind: 'reset', value: [{ kind: 'assistant', value: text }] }])
  screen.renderer.flush()
  return { screen, asked }
}

test('the passages a reply drew on are cards with their title, length and source', async () => {
  const { screen } = await reply(['Here.', '', block('context', { chunks: [{ title: 'The parser', body: 'reads blocks', source: 'parse.rs' }] })].join('\n'))
  for (const words of ['Passages used', 'The parser', '12 characters', 'reads blocks', 'parse.rs']) await screen.shows(words)
  expect(screen.said()).not.toContain('"chunks"')
  screen.unmount()
}, 120_000)

test('a recommendation shows the first choice, lets another be taken, and Accept tells the agent', async () => {
  const { screen, asked } = await reply(
    block('recommendation', { question: 'Which store?', options: [{ short: 'SQLite', body: 'It is already here.', confidence: 3 }, { short: 'Files', body: 'Simple.', confidence: 1 }] }),
  )
  for (const words of ['Which store?', 'It is already here.', 'High confidence', 'Alternatives', 'Accept']) await screen.shows(words)
  expect(screen.said()).not.toContain('Other options')

  await screen.press('card-0-0-more')
  await screen.shows('Other options')
  await screen.shows('Low confidence')
  await screen.press('card-0-0-option-1')
  await screen.shows('Simple.')
  await screen.press('card-0-0-accept')
  await screen.shows('Accepted')
  await screen.press('card-0-0-accept')
  expect(asked).toEqual([['send', { text: 'About "Which store?": go with "Files".', quotes: [], attachments: [], thinking: 'medium' }]])
  screen.unmount()
}, 120_000)

test('a chart is drawn with every label and value written under it', async () => {
  const kinds = ['bar', 'line', 'pie'].map(kind => block('chart', { kind, title: `Time as ${kind}`, labels: ['build', 'test'], values: [12.5, 3], unit: 's' }))
  const { screen } = await reply(kinds.join('\n\n'))
  for (const words of ['Time as bar', 'Time as line', 'Time as pie', 'build', '12.5 s', '3 s']) await screen.shows(words)
  for (const at of [0, 1, 2]) expect(await screen.there(`chart-0-${at}`)).toBe(true)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)

test('a block that is not a card stays shown as it was written', async () => {
  const { screen } = await reply('```chart\n{"kind":"bar"}\n```')
  await screen.until(() => screen.said().includes('"kind":"bar"'))
  screen.unmount()
}, 120_000)

test('bars stand on an axis in proportion, a point says its value under the pointer, and a pie lists every slice', async () => {
  const bar = block('chart', { kind: 'bar', title: 'Calls', labels: ['a', 'b', 'c'], values: [10, 40, 20], unit: 'calls' })
  const pie = block('chart', { kind: 'pie', title: 'Share', labels: ['x', 'y'], values: [1, 3], unit: '' })
  const { screen } = await reply(`${bar}\n\n${pie}`)
  await screen.shows('Calls')
  const tall = (await screen.window.getByTestId('chart-0-0-bar-1').bounds()).height
  const short = (await screen.window.getByTestId('chart-0-0-bar-0').bounds()).height
  expect(tall / short).toBeGreaterThan(3.5)
  expect(tall / short).toBeLessThan(4.5)
  // The plot takes the column's width, like the words.
  expect((await screen.window.getByTestId('chart-0-0').bounds()).width).toBeGreaterThan(500)
  await screen.hover('chart-0-0-point-1')
  await screen.shows('b: 40 calls')
  await screen.shows('25%')
  await screen.shows('75%')
  expect(await screen.there('chart-0-1-pie')).toBe(true)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)
