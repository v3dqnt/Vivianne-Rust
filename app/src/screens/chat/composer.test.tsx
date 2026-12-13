// The message box's choices, drawn over a stand-in conversation: no provider is asked what models it has.
import { expect, test } from 'bun:test'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { Surface, ThemeProvider } from '../../ui/theme'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

test('a command, a model, a thinking level and a file are chosen, and the newest run is undone', async () => {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const { render, renderer, unmount } = createTestRoot({ width: 900, height: 700 })
  render(
    <ThemeProvider>
      <Surface>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
          <Chat store={store} />
        </div>
      </Surface>
    </ThemeProvider>,
  )
  const window = await connectTest(renderer)
  const said = () => [...renderer.getAllText(), ...renderer.getPaintedText()].join('\n')
  const until = async (done: () => boolean | Promise<boolean>) => {
    const end = Date.now() + 15_000
    while (!(await done())) {
      if (Date.now() > end) throw new Error(`timed out: ${said()} ${JSON.stringify(asked)}`)
      await Bun.sleep(30)
      renderer.flush()
    }
  }
  const there = async (testId: string) => (await window.getByTestId(testId).count()) > 0
  const press = async (testId: string) => {
    await until(() => there(testId))
    await window.getByTestId(testId).click()
    renderer.flush()
  }

  // Enter takes the offered command instead of sending what is half typed.
  await press('composer')
  renderer.simulateKeystrokes('/ p l')
  await until(() => there('suggestion-0'))
  renderer.simulateKeystrokes('enter')
  await until(() => asked.some(call => call[0] === 'command'))
  expect(asked.filter(call => call[0] === 'send')).toEqual([])
  expect(store.snapshot().draft).toBe('')

  await press('model')
  await press('model-demo-small')
  expect(asked.at(-1)).toEqual(['selectModel', 'demo', 'small'])
  if (!(await there('effort-high'))) await press('model')
  await press('effort-high')
  store.closePicker()

  store.addAttachments(['C:/work/notes.txt', 'C:/work/old.txt', 'C:/work/notes.txt'])
  await until(() => said().includes('notes.txt'))
  await press('detach-C:/work/old.txt')

  await press('composer')
  renderer.simulateKeystrokes('g o')
  await until(() => store.snapshot().draft === 'go')
  renderer.simulateKeystrokes('enter')
  await until(() => asked.some(call => call[0] === 'send'))
  expect(asked.at(-1)).toEqual(['send', { text: 'go', quotes: [], attachments: ['C:/work/notes.txt'], thinking: 'high' }])
  expect(store.snapshot().attachments).toEqual([])

  store.apply([
    // What a thread has used is not shown under the box: the box stays quiet.
    { kind: 'reset', value: [{ kind: 'user', value: 'go' }] },
    { kind: 'changes', value: { undoable: true, summary: null } },
    { kind: 'sign_in', value: { agent: 'codex', name: 'Codex', command: 'codex login' } },
    { kind: 'figures', value: { branch: 'main', usage: '1.2k tokens', plan: null, contextWindow: null } },
  ])
  await until(() => said().includes('codex login'))
  expect(said()).not.toContain('1.2k tokens')
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })
  await press('signed-in')
  expect(asked.at(-1)).toEqual(['signedIn', 'Codex'])
  await press('undo-run')
  expect(asked.some(call => call[0] === 'undoLastRun')).toBe(false)
  await until(() => said().includes('src/new.rs'))
  await press('undo-yes')
  await until(() => said().includes('This will delete 1 file the run created, put back 1 file.'))
  expect(asked.some(call => call[0] === 'undoApply')).toBe(false)
  await press('undo-sure')
  expect(asked.at(-1)).toEqual(['undoApply', 'run', 0, ['src/main.rs', 'src/new.rs'], true])
  unmount()
}, 60_000)
