// The message box's choices, drawn over a stand-in conversation: no provider is asked what models it has.
import { expect, test } from 'bun:test'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { Surface, ThemeProvider } from '../../ui/theme'
import { Chat } from './Chat'
import { createThreadStore, type Calls } from './store'

function standIn() {
  const asked: unknown[][] = []
  const chat: Calls = {
    items: () => [],
    controls: () => ({ mode: 'ask', sandbox: 'workspace-write', team: null }),
    send: message => void asked.push(['send', message]),
    cancel: () => {},
    answer: () => true,
    setMode: mode => void asked.push(['setMode', mode]),
    setSandbox: mode => void asked.push(['setSandbox', mode]),
    lookUpModels: () => void asked.push(['lookUpModels']),
    models: () => [{ provider: 'demo', id: 'small', name: 'Small model', contextWindow: 8000, tools: true }],
    selectModel: (provider, id) => void asked.push(['selectModel', provider, id]),
    suggest: async text => (text === '/pl' ? [{ group: 'Commands', label: '/plan', detail: 'Plan first', text: '', cursor: 0, command: '/plan' }] : []),
    command: name => (asked.push(['command', name]), null),
    undoLastRun: () => void asked.push(['undoLastRun']),
    signedIn: name => void asked.push(['signedIn', name]),
  }
  return { chat, asked }
}

test('a command, a model, a thinking level and a file are chosen, and the newest run is undone', async () => {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat)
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
  await press('model')
  await press('thinking-high')
  await press('picker-done')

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
    { kind: 'changes', value: { undoable: true, summary: null } },
    { kind: 'sign_in', value: { agent: 'codex', name: 'Codex', command: 'codex login' } },
    { kind: 'figures', value: { branch: 'main', usage: '1.2k tokens', plan: null, contextWindow: null } },
  ])
  await until(() => said().includes('1.2k tokens') && said().includes('codex login'))
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })
  await press('signed-in')
  expect(asked.at(-1)).toEqual(['signedIn', 'Codex'])
  await press('undo-run')
  expect(asked.some(call => call[0] === 'undoLastRun')).toBe(false)
  await press('undo-yes')
  expect(asked.at(-1)).toEqual(['undoLastRun'])
  unmount()
}, 60_000)
