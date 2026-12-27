// Work sent from the phone has its own lines in the sidebar, above this project's threads.
import { expect, test } from 'bun:test'
import { createTestRoot } from '@gpuix/react/testing'
import type { ReactNode } from 'react'
import type { Sidebar, ThreadRow } from '../../bridge'
import { ThemeProvider } from '../../ui/theme'
import { Threads } from './Threads'
import type { Shell } from './useShell'

const row: ThreadRow = { id: 'p1', title: 'Make the report', running: true, open: true, by: 'superbot', standing: 'working' }
const sidebar: Sidebar = { name: 'shop', workspace: '/no/where', hue: 0, banner: null, open: [], moreOpen: null, saved: [], folders: [], phone: [row] }
const shell = { page: { name: 'home' }, session: { thread: () => undefined } } as unknown as Shell

test('a job from the phone is listed under its own heading', () => {
  const { render, renderer, unmount } = createTestRoot({ width: 300, height: 400 })
  const drawn = (node: ReactNode) => <ThemeProvider>{node}</ThemeProvider>
  render(drawn(<Threads sidebar={sidebar} shell={shell} pickFolder={() => {}} />))
  renderer.flush()
  const text = renderer.getAllText()
  expect(text).toContain('From your phone')
  expect(text).toContain('Make the report')
  render(drawn(<Threads sidebar={{ ...sidebar, phone: [] }} shell={shell} pickFolder={() => {}} />))
  renderer.flush()
  expect(renderer.getAllText()).not.toContain('From your phone')
  unmount()
})
