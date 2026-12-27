import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { fitted, offered } from './HandBar'
import { grouped } from './Known'
import { standIn } from './standIn'
import { Superbot, standing, type SuperbotTab } from './Superbot'
import { routed, stands, waiting } from './Works'

const open = async (fake: ReturnType<typeof standIn>, tab?: SuperbotTab, opened: string[] = []) =>
  mount(<Superbot calls={fake.calls} thread={fake.thread} onOpenThread={id => opened.push(id)} tab={tab} />, 1180, 820)

test('a pick that no longer fits its place is dropped', () => {
  const { page } = standIn()
  const all = { project: 'p1', thread: 't1', model: { seat: 'claude', id: 'opus' }, thinking: 'high' }
  expect(fitted(page, { place: 'here', ...all })).toEqual({ place: 'here', ...all })
  expect(fitted(page, { place: 'studio', ...all })).toEqual({ place: 'studio', project: 'p1', thread: 't1' })
  expect(fitted(page, { place: 'here', project: 'p2' })).toEqual({ place: 'here' })
  expect(fitted(page, { model: { seat: 'claude', id: 'haiku' }, thinking: 'high' })).toEqual({ model: { seat: 'claude', id: 'haiku' } })
  expect(offered(page, { place: 'cloud' }).models).toEqual([])
})

test('questions come before what ended, and what goes on does not wait', () => {
  const { page } = standIn()
  expect(waiting(page.works).map(work => work.id)).toEqual(['w1', 'w4', 'w5'])
  expect(standing(page)).toBe('3 things need you')
  expect(routed(page.works[0]!)).toBe('storefront on this computer · Claude Opus, high thinking · sent from your phone')
  expect(stands(page.works[3]!)).toBe('Settled, #142 merged')
})

test('memory is searched by every word, in what it is about and what it says', async () => {
  const facts = await standIn().calls.memory('life')
  expect(grouped(facts, 'riya pune').flatMap(([, list]) => list.map(fact => fact.id))).toEqual(['f1'])
  expect(grouped(facts, '').map(([about]) => about)).toEqual(['Riya', 'You'])
})

test('a question is answered from the page, and a thread opens from its row', async () => {
  const fake = standIn()
  const opened: string[] = []
  const screen = await open(fake, 'needs', opened)
  await screen.press('allow-w1')
  await screen.until(() => fake.asked.some(call => call[0] === 'answer'))
  expect(fake.asked).toContainEqual(['answer', 'w1', 'a1', 'allow'])
  await screen.press('work-w4')
  expect(opened).toEqual(['t4'])
  screen.unmount()
})

test('where work goes is picked under the message box', async () => {
  const fake = standIn()
  const screen = await open(fake)
  await screen.press('hand-place')
  await screen.press('menu-place-here')
  await screen.until(() => fake.asked.some(call => call[0] === 'setHand'))
  expect(fake.asked).toContainEqual(['setHand', 'new', { place: 'here' }])
  screen.unmount()
})

test('with sync off the page says so and turns it on', async () => {
  const fake = standIn({ blocked: 'syncOff' })
  const screen = await open(fake)
  await screen.press('superbot-sync')
  await screen.until(() => fake.asked.length > 0)
  expect(fake.asked).toContainEqual(['setSync', true])
  screen.unmount()
})
