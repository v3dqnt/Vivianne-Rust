// The agent's questions: options with pictures, the person's own words, and what is shown once it is answered.
import { expect, test } from 'bun:test'
import type { AskQuestion, Item } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const db: AskQuestion = {
  id: 'db',
  question: 'Which database?',
  header: 'Storage',
  options: [
    { label: 'Postgres', description: 'Shared, needs a server' },
    { label: 'SQLite', diagram: { nodes: [{ id: 'app', label: 'App' }, { id: 'file', label: 'One file', kind: 'store' }], edges: [{ from: 'app', to: 'file' }] } },
  ],
}

async function open(items: Item[]) {
  const calls = standIn()
  const store = createThreadStore(calls.chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  store.apply([{ kind: 'reset', value: items }])
  return { screen, calls }
}

test('a question shows its words, its options with their pictures, and sends what was picked', async () => {
  const { screen, calls } = await open([{ kind: 'question', value: { id: 'ask-1', questions: [db], answer: null } }])
  await screen.shows('Which database?')
  for (const words of ['Needs your answer', 'Shared, needs a server', 'App -> One file']) expect(screen.said()).toContain(words)
  await screen.press('option-db-SQLite')
  await screen.press('send-answers-ask-1')
  expect(calls.asked).toContainEqual(['answerQuestions', 'ask-1', { answers: [{ id: 'db', selected: ['SQLite'] }] }])
  screen.unmount()
}, 120_000)

test('skipping sends an empty answer, and an answered question says what was chosen', async () => {
  const { screen, calls } = await open([
    { kind: 'question', value: { id: 'ask-1', questions: [db], answer: null } },
    { kind: 'question', value: { id: 'ask-2', questions: [db], answer: { answers: [{ id: 'db', selected: ['Postgres'] }] } } },
  ])
  await screen.shows('Which database?')
  expect(await screen.there('send-answers-ask-2')).toBe(false)
  expect(screen.said()).toContain('Answered')
  expect(screen.said()).toContain('Postgres')
  await screen.press('send-answers-ask-1')
  expect(calls.asked).toContainEqual(['answerQuestions', 'ask-1', { answers: [{ id: 'db', selected: [] }] }])
  screen.unmount()
}, 120_000)
