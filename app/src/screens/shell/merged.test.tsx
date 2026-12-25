// Across the app: no header is ruled off from what is under it, nothing is edged with a line, a thread's own moves are
// on its row's right click, the sidebar's head is low, and output is wrapped rather than run off to the side.
import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { ReactNode } from 'react'
import { mount } from '../../ui/harness'
import { edged, tree } from '../../ui/looked'
import { Patch } from '../../ui/patch'
import { Reply } from '../chat/Reply'
import { ToolView } from '../chat/ToolView'
import { Issues, type IssuesRepository } from '../issues/Issues'
import { backend } from '../settings/backend'
import { Settings } from '../settings/Settings'
import { App } from './App'
import { createSession } from './session'

const folder = () => mkdtempSync(join(tmpdir(), 'viv-merged-'))

test('a conversation has no lines about it, a low head, and its moves on the right click of its row', async () => {
  const picked = folder()
  const session = createSession(folder())
  const screen = await mount(<App session={session} pickFolder={async () => picked} />)
  await screen.press('new-thread')
  await screen.type('composer', 'h i')
  screen.renderer.simulateKeystrokes('enter')
  await screen.shows('lay of the land')

  expect(edged(screen.renderer)).toEqual([])
  expect(await screen.there('conversation-menu')).toBe(false)
  expect((await screen.window.getByTestId('head').bounds()).height).toBeLessThanOrEqual(90)

  const row = tree(screen.renderer).map(({ node }) => node.testId).find(id => id?.startsWith('thread-'))!
  const box = await screen.window.getByTestId(row).bounds()
  screen.renderer.nativeSimulateClick(box.x + box.width / 2, box.y + box.height / 2, 2)
  await screen.shows('Export with attachments (ZIP)…')
  await screen.press('menu-export-markdown')
  await screen.shows('Exported to')
  expect(readdirSync(picked)).toHaveLength(1)

  await screen.press('page-git')
  await screen.press('git-changes')
  await screen.until(() => screen.there('pane-list'))
  expect(edged(screen.renderer)).toEqual([])
  screen.unmount()
}, 120_000)

test('Settings has no lines, and sits in the middle of its room', async () => {
  for (const at of ['appearance', 'reliability']) {
    const screen = await mount(<Settings folder={folder()} api={backend} at={at} />, 1100, 900)
    await screen.until(() => screen.there('settings-column'))
    expect(edged(screen.renderer)).toEqual([])
    const column = await screen.window.getByTestId('settings-column').bounds()
    const room = await screen.window.getByTestId('settings-room').bounds()
    expect(Math.abs(column.x - room.x - (room.x + room.width - column.x - column.width))).toBeLessThanOrEqual(2)
    // The first card follows the page's name and what it is for, with no gulf between them.
    const about = await screen.window.getByTestId('settings-about').bounds()
    expect(about.height).toBeLessThan(80)
    if (at === 'appearance') await screen.until(() => screen.there('mode-dark'))
    if (at === 'appearance') expect((await screen.window.getByTestId('mode-dark').bounds()).y - about.y - about.height).toBeLessThan(140)
    screen.unmount()
  }
}, 120_000)

test('Issues is two cards with no lines, and a message box to write in', async () => {
  const row = { number: 3, title: 'The timer drifts', open: true, author: 'sam', comments: 0, updated: 'today', labels: [] }
  const repo: IssuesRepository = {
    issues: async () => ({ rows: [row], capped: false }),
    issue: async () => ({ row, url: 'https://example.com/3', opened: 'yesterday', body: 'It loses a second.', comments: [], problem: null }),
    createIssue: async () => 4,
    setIssueOpen: async () => {},
    comment: async () => {},
  }
  const screen = await mount(<Issues repository={repo} linear={{ connected: async () => false, assigned: async () => ({ issues: [], more: false }) }} />)
  await screen.press('issue-3')
  await screen.shows('It loses a second.')
  expect(edged(screen.renderer)).toEqual([])
  const shadows = tree(screen.renderer).filter(({ node }) => node.testId?.startsWith('pane-') && (node.style?.boxShadow as unknown[] | undefined)?.length)
  // Flat, as in `DESIGN.md`: a tone and no shadow.
  expect(shadows).toEqual([])
  screen.unmount()
}, 120_000)

/** No part of what is drawn is a native code block, which cannot wrap, or text told not to. */
async function wraps(node: ReactNode, words: string) {
  const screen = await mount(node, 420, 400)
  await screen.shows(words)
  const nodes = tree(screen.renderer)
  expect(nodes.filter(({ node }) => node.type === 'code' || node.type === 'diff' || node.style?.whiteSpace === 'nowrap')).toEqual([])
  const line = await screen.window.getByTestId('long').bounds()
  expect(line.width).toBeLessThanOrEqual(420)
  expect(line.height).toBeGreaterThan(30)
  screen.unmount()
}

const LONG = `const everything = ${'"a long run of words" + '.repeat(8)}""`

test('output and a diff wrap; source in a reply is coloured and scrolls inside its card, never widening the page', async () => {
  const box = (node: ReactNode) => <div style={{ display: 'flex', flexDirection: 'column', width: 400 }}>{node}</div>
  await wraps(box(<div testId="long" style={{ display: 'flex', flexDirection: 'column' }}><ToolView id="a" body={{ kind: 'plain' }} output={LONG} /></div>), 'everything')
  await wraps(box(<div testId="long" style={{ display: 'flex', flexDirection: 'column' }}><Patch patch={`@@ -1 +1 @@\n-old\n+${LONG}\n`} /></div>), 'everything')
  // Source is the one thing drawn as a native code block: coloured by its language, its long line scrolling in its card.
  const screen = await mount(box(<div testId="long" style={{ display: 'flex', flexDirection: 'column' }}><Reply source={`\`\`\`ts\n${LONG}\n\`\`\``} /></div>), 420, 400)
  await screen.until(() => tree(screen.renderer).some(({ node }) => node.type === 'code'))
  const card = tree(screen.renderer).find(({ node }) => node.type === 'code')!.node
  expect(card.text ?? JSON.stringify(card)).toContain('everything')
  expect((await screen.window.getByTestId('long').bounds()).width).toBeLessThanOrEqual(420)
  screen.unmount()
}, 120_000)
