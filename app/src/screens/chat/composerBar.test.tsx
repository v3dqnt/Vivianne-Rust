// The message box and its row of buttons.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

async function open() {
  const { chat, asked, team, agent, taken } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} onSettings={() => void asked.push(['settings'])} />
    </div>,
  )
  const sent = () => asked.filter(call => call[0] === 'send')
  return { screen, store, asked, sent, team, agent, taken }
}

test('the empty box says who it writes to, and in plan mode what to describe', async () => {
  const { screen, store } = await open()
  await screen.shows('Message Vivianne…')
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: 'workspace-write', team: null } }])
  await screen.shows('Describe your task to generate a plan')
  screen.unmount()
}, 120_000)

test('Send waits for words or a file, a file alone can be sent, and while a run works the button stops it', async () => {
  const { screen, store, asked, sent } = await open()
  await screen.press('send')
  expect(sent()).toEqual([])

  store.addAttachments(['C:/work/notes.txt'])
  await screen.shows('notes.txt')
  await screen.press('send')
  expect(sent()).toEqual([['send', { text: '', quotes: [], attachments: ['C:/work/notes.txt'], thinking: 'medium' }]])

  store.apply([{ kind: 'running', value: true }])
  await screen.until(async () => !(await screen.there('send')))
  await screen.press('stop')
  expect(asked.at(-1)).toEqual(['cancel'])
  // Voice is not there yet, but its place is.
  expect(await screen.there('voice')).toBe(true)
  screen.unmount()
}, 120_000)

test('files dropped on the box go along with the next message', async () => {
  const { screen, store } = await open()
  await screen.until(() => screen.there('composer-card'))
  const card = await screen.window.getByTestId('composer-card').bounds()
  // The wrapper has no call of its own for a drop: it goes to the native renderer, and what it raises is handed on.
  const { native } = screen.renderer as unknown as { native: { simulateFileDrop(x: number, y: number, paths: string[]): void } }
  native.simulateFileDrop(card.x + card.width / 2, card.y + 10, ['C:/work/a.rs', 'C:/work/b.rs'])
  screen.renderer.dispatchNativeEvents()
  await screen.until(() => store.snapshot().attachments.length === 2)
  await screen.shows('a.rs')
  screen.unmount()
}, 120_000)

test('one selector names what the agent may do, and its menu sets the mode and the file access', async () => {
  const { screen, store, asked } = await open()
  // A held-back file access is named on the button, so a limit is never out of sight.
  await screen.shows('Ask for approval · Workspace Write')
  await screen.press('access')
  for (const words of ['Ask for approval: You approve each change.', 'Auto: Acts without asking.', 'Plan: Changes nothing.', 'File access', 'Read Only', "Workspace Write (this machine can't: commands are refused)", 'Full access']) await screen.shows(words)
  await screen.press('menu-mode-auto')
  expect(asked.at(-1)).toEqual(['setMode', 'auto'])

  await screen.press('access')
  await screen.press('menu-access-read-only')
  expect(asked.at(-1)).toEqual(['setSandbox', 'read-only'])

  // Full access takes the limits away, so it is asked about first.
  await screen.press('access')
  await screen.press('menu-access-danger-full-access')
  await screen.shows('Enable Full access?')
  expect(screen.said()).toContain('Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.')
  expect(asked.at(-1)).toEqual(['setSandbox', 'read-only'])
  await screen.press('access-yes')
  expect(asked.at(-1)).toEqual(['setSandbox', 'danger-full-access'])

  store.apply([{ kind: 'controls', value: { mode: 'auto', sandbox: 'danger-full-access', team: null } }])
  await screen.until(async () => (await screen.window.getByTestId('access').textContent()) === 'Auto')
  screen.unmount()
}, 120_000)

test('while planning a chip says so and leaves plan mode; a coding agent has no file access to choose', async () => {
  const { screen, store, asked } = await open()
  await screen.until(() => screen.there('access'))
  expect(await screen.there('plan-chip')).toBe(false)
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: null, team: null } }])
  await screen.press('plan-chip')
  expect(asked.at(-1)).toEqual(['leavePlan'])
  await screen.press('access')
  await screen.shows('Auto: Acts without asking.')
  expect(screen.said()).not.toContain('File access')
  screen.unmount()
}, 120_000)

test('the caret stays in the box when the first words move it to the bottom', async () => {
  const { screen, store } = await open()
  await screen.type('composer', 'h i')
  await screen.until(() => store.snapshot().draft === 'hi')
  store.apply([{ kind: 'reset', value: [{ kind: 'user', value: 'earlier' }] }])
  await screen.shows('earlier')
  screen.renderer.simulateKeystrokes('x')
  await screen.until(() => store.snapshot().draft === 'hix')
  screen.unmount()
}, 120_000)

test('a thread nothing has been said in takes the typing at once', async () => {
  const { screen, store } = await open()
  await screen.until(() => screen.there('composer'))
  screen.renderer.simulateKeystrokes('h i')
  await screen.until(() => store.snapshot().draft === 'hi')
  screen.unmount()
}, 120_000)

test('the box names the project and its branch: another is picked or added there, and the branch opens Git', async () => {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const place = {
    name: 'Vivianne',
    path: 'C:/work/Vivianne',
    folders: [
      { name: 'Vivianne', path: 'C:/work/Vivianne', current: true, working: false },
      { name: 'other', path: 'C:/work/other', current: false, working: false },
    ],
    pick: (path: string) => void asked.push(['pick', path]),
    add: () => void asked.push(['add']),
    git: () => void asked.push(['git']),
  }
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} place={place} />
    </div>,
  )
  store.apply([{ kind: 'figures', value: { branch: 'trunk', usage: null, plan: null, contextWindow: null } }])
  await screen.until(() => screen.there('composer-branch'))
  // Named once, beside the project, not again over the box.
  expect(screen.renderer.getAllText().filter(words => words === 'trunk')).toHaveLength(1)
  await screen.press('composer-branch')
  expect(asked.at(-1)).toEqual(['git'])

  await screen.press('project')
  await screen.shows('Add a folder…')
  // Picking the one that shows changes nothing.
  await screen.press('menu-folder-C:/work/Vivianne')
  expect(asked.at(-1)).toEqual(['git'])
  await screen.press('project')
  await screen.press('menu-folder-C:/work/other')
  expect(asked.at(-1)).toEqual(['pick', 'C:/work/other'])
  await screen.press('project')
  await screen.press('menu-add-folder')
  expect(asked.at(-1)).toEqual(['add'])
  screen.unmount()
}, 120_000)

test('the thinking button names the level, its menu sets it, and turns agent teamwork on and off where there is one', async () => {
  const { screen, store, asked, team } = await open()
  const named = (words: string) => screen.until(async () => (await screen.window.getByTestId('thinking').textContent()) === words)
  await screen.until(() => screen.there('thinking'))
  await named('Medium')
  await screen.press('thinking')
  for (const words of ['Off', 'Low', 'High']) await screen.shows(words)
  expect(screen.said()).not.toContain('Enable agent teamwork')
  await screen.press('menu-thinking-high')
  await named('High')

  store.apply([{ kind: 'controls', value: { mode: 'ask', sandbox: 'workspace-write', team: true } }])
  await screen.press('thinking')
  await screen.shows('A shared task board; uses more tokens')
  await screen.press('menu-team')
  expect(asked.at(-1)).toEqual(['setTeam', false])

  // Once the model has been asked anything, turning it off costs tokens, so it is asked about first.
  team.askFirst = true
  const before = asked.length
  await screen.press('thinking')
  await screen.press('menu-team')
  await screen.shows('Turn off agent teamwork?')
  expect(screen.said()).toContain("The shared task tools and their instructions stop. Tasks on the board are kept. The model's cache may be lost, which costs more tokens.")
  expect(asked).toHaveLength(before)
  await screen.press('team-yes')
  expect(asked.at(-1)).toEqual(['setTeam', false])
  screen.unmount()
}, 120_000)

test('the model button names the model, cut short, over a list that is searched, with a way to Settings', async () => {
  const { screen, store, asked } = await open()
  const named = (words: string) => screen.until(async () => (await screen.window.getByTestId('model').textContent()) === words)
  store.apply([{ kind: 'model', value: { provider: 'demo', model: 'a-very-long-model-name-that-goes-on' } }])
  await screen.until(() => screen.there('model'))
  await named('a-very-long-model-name-t…')

  await screen.press('model')
  await screen.shows('Search models')
  await screen.shows('Small model')
  await screen.shows('Big model')
  // The box takes the typing at once; Enter picks the marked one.
  screen.renderer.simulateKeystrokes('b i g')
  await screen.until(async () => !(await screen.there('model-demo-small')))
  screen.renderer.simulateKeystrokes('enter')
  expect(asked.at(-1)).toEqual(['selectModel', 'other', 'big'])
  await screen.until(async () => !(await screen.there('model-list')))

  await screen.press('model')
  screen.renderer.simulateKeystrokes('z z z')
  await screen.shows('No models found. Save a provider key in Settings.')
  await screen.press('manage-models')
  expect(asked.at(-1)).toEqual(['settings'])
  await screen.until(async () => !(await screen.there('model-list')))

  await screen.press('model')
  await screen.press('model-demo-small')
  expect(asked.at(-1)).toEqual(['selectModel', 'demo', 'small'])
  screen.unmount()
}, 120_000)

test('what is attached shows its name and size, a folder is not taken, and each can be dropped', async () => {
  const { screen, store } = await open()
  store.addAttachments(['C:/work/notes.txt', 'C:/work/folder'])
  await screen.shows('notes.txt')
  await screen.shows('12 KB')
  expect(store.snapshot().attachments).toEqual(['C:/work/notes.txt'])
  await screen.press('detach-C:/work/notes.txt')
  await screen.until(() => store.snapshot().attachments.length === 0)
  screen.unmount()
}, 120_000)

test('a coding agent has a menu of its own models, which says when none are known yet', async () => {
  const { screen, store, asked, agent } = await open()
  await screen.until(() => screen.there('model'))
  expect(await screen.there('agent-model')).toBe(false)

  agent.models = { label: 'Default model', current: null, models: [] }
  store.apply([{ kind: 'model', value: { provider: 'agent', model: 'claude' } }])
  await screen.press('agent-model')
  await screen.shows('Send a message first: the agent lists its models when it starts')
  // The same button closes it.
  await screen.press('agent-model')

  // Once it has run it has listed them.
  agent.models = { label: 'Sonnet', current: 'sonnet', models: [{ id: 'sonnet', name: 'Sonnet' }, { id: 'opus', name: 'Opus' }] }
  store.apply([{ kind: 'running', value: true }, { kind: 'running', value: false }])
  await screen.until(async () => (await screen.window.getByTestId('agent-model').textContent()) === 'Sonnet')
  await screen.press('agent-model')
  await screen.press('menu-agent-opus')
  expect(asked.at(-1)).toEqual(['setAgentModel', 'opus'])
  await screen.until(async () => (await screen.window.getByTestId('agent-model').textContent()) === 'Opus')
  screen.unmount()
}, 120_000)

test('while a run works Enter says the words to it, files and quotes wait, and words it cannot take stay in the box', async () => {
  const { screen, store, sent, taken } = await open()
  store.addAttachments(['C:/work/notes.txt'])
  await screen.shows('notes.txt')
  store.apply([{ kind: 'running', value: true }])

  taken.next = 'words'
  await screen.press('composer')
  // A person's Enter comes a frame after their last letter, so the box has drawn what it holds.
  const type = async (keys: string, draft: string) => {
    screen.renderer.simulateKeystrokes(keys)
    await screen.until(() => store.snapshot().draft === draft)
    await Bun.sleep(100)
    screen.renderer.flush()
    screen.renderer.simulateKeystrokes('enter')
  }
  await type('h i', 'hi')
  await screen.until(() => sent().length === 1)
  expect(store.snapshot().draft).toBe('')
  await Bun.sleep(100)
  screen.renderer.flush()
  // A run only takes words: the file goes with the next message.
  expect(store.snapshot().attachments).toEqual(['C:/work/notes.txt'])

  // A coding agent that cannot be steered takes nothing, so nothing typed is lost.
  taken.next = 'nothing'
  await type('g o', 'go')
  await screen.until(() => sent().length === 2)
  expect(store.snapshot().draft).toBe('go')
  expect(store.snapshot().attachments).toEqual(['C:/work/notes.txt'])
  screen.unmount()
}, 120_000)
