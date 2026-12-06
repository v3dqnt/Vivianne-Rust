// The chat's look: nothing in it is edged with a line, what stands off the page does so with a shadow, and the quieter
// words are set in the second typeface.
import { expect, test } from 'bun:test'
import type { Item } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

interface Node {
  testId?: string
  style?: Record<string, unknown>
  text?: string
  children?: Node[]
}

const walk = (node: Node, above: Node[] = []): { node: Node; above: Node[] }[] => [{ node, above }, ...(node.children ?? []).flatMap(child => walk(child, [...above, node]))]

const ITEMS: Item[] = [
  { kind: 'user', value: '> the first passage\n\nwhy that?' },
  { kind: 'thought', value: 'Looking at the parser.' },
  { kind: 'tool', value: { id: 't1', name: 'shell', args: {}, details: null, header: { symbol: 'terminal', verb: 'Ran', target: 'cargo test', chip: ['failed', 'bad'] }, body: { kind: 'failed' }, output: 'boom', is_error: true } },
  { kind: 'approval', value: { id: 'a1', title: 'rm build', answer: null } },
  { kind: 'alert', value: ['warning', 'The model did not answer for a long while, so the run was stopped before it finished its work.'] },
  { kind: 'assistant', value: 'Because of the parser.' },
]

async function thread(items: Item[]) {
  const { chat } = standIn()
  const store = createThreadStore({ ...chat, items: () => items }, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} project="demo" />
    </div>,
    900,
    900,
    undefined,
    { font: 'General Sans' },
  )
  const nodes = () => {
    screen.renderer.flush()
    return walk(screen.renderer.toJSON() as unknown as Node)
  }
  return { screen, store, nodes }
}

const edged = (nodes: ReturnType<typeof walk>) =>
  nodes.filter(({ node }) => Object.entries(node.style ?? {}).some(([name, value]) => /^border(Top|Right|Bottom|Left)?Width$/.test(name) && Number(value) > 0)).map(({ node, above }) => node.testId ?? [...above].reverse().find(up => up.testId)?.testId ?? 'unnamed')

const shadowed = (nodes: ReturnType<typeof walk>, testId: string) => {
  const found = nodes.find(({ node }) => node.testId === testId)
  return ((found?.node.style?.boxShadow as unknown[] | undefined) ?? []).length > 0
}

test('nothing in a conversation or its message box is edged with a line, and the box stands off the page', async () => {
  const { screen, store, nodes } = await thread(ITEMS)
  store.addAttachments(['C:/work/notes.txt'])
  store.quote('a passage')
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: 'workspace-write', team: null } }])
  await screen.shows('notes.txt')
  expect(edged(nodes())).toEqual([])
  expect(shadowed(nodes(), 'composer-card')).toBe(true)
  screen.unmount()
}, 120_000)

test('an empty thread has no lines either, and its quieter words are in the second typeface', async () => {
  const { screen, nodes } = await thread([])
  await screen.shows('Summarise this project')
  expect(edged(nodes())).toEqual([])
  const face = (words: string) => {
    const { node, above } = nodes().find(({ node }) => node.text === words)!
    return [...above, node].reverse().map(up => up.style?.fontFamily).find(Boolean)
  }
  expect(face('What are we working on?')).toBe('General Sans')
  expect(face('Ask about demo, or have the agent change something in it.')).toBe('Quicksand')
  expect(face('Summarise this project')).toBe('Quicksand')
  expect(face('Medium')).toBe('Quicksand')
  screen.unmount()
}, 120_000)
