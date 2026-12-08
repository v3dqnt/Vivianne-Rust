// Lists and tables in a reply: drawn by hand, so their marks, rows and cells are what the reader sees.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const REPLY = [
  'Before the list.',
  '',
  '- First point with **bold** words',
  '  - A nested one',
  '    - And one deeper',
  '- Second point',
  '',
  '1. One',
  '2. Two',
  '',
  '- [x] Done task',
  '- [ ] Open task',
  '',
  '| Tool | Cost | Notes |',
  '| :--- | ---: | :---: |',
  '| `ls` | 1 | lists a folder |',
  '| `grep` | 12 | searches many files for a pattern and says where |',
  '',
  'After the table.',
].join('\n')

test('a list and a table are drawn with their marks, rows and cells', async () => {
  const { chat } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    900,
    900,
  )
  store.apply([{ kind: 'reset', value: [{ kind: 'assistant', value: REPLY }] }])
  screen.renderer.flush()
  for (const words of ['First point', 'A nested one', 'And one deeper', 'Done task', 'Tool', 'lists a folder', 'After the table.']) await screen.shows(words)
  expect(await screen.there('task-done')).toBe(true)
  expect(await screen.there('task-open')).toBe(true)
  expect(await screen.there('table')).toBe(true)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)
