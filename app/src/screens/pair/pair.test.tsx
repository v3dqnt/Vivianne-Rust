// Pair drawn offscreen over a stand-in: no partner is looked for.
import { expect, test } from 'bun:test'
import type { Pairing } from '../../bridge'
import { mount } from '../../ui/harness'
import { Pair, type PairCalls } from './Pair'

test('a partner code is entered and the pairing asked for', async () => {
  const asked: unknown[][] = []
  const page: Pairing = { paired: false, myCode: 'AB-12', status: 'Not paired', tone: 'idle', connected: false, notes: [], chat: [], activity: [], lastSync: null, usage: '', problem: null }
  const calls = { read: async () => page, pair: async (...what: unknown[]) => (asked.push(what), page) } as unknown as PairCalls
  const screen = await mount(<Pair calls={calls} watch={() => {}} />)
  await screen.shows('Your code: AB-12')
  await screen.type('pair-name', 's a m')
  await screen.type('pair-code', 'x y')
  await screen.press('pair')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['sam', 'xy', ''])
  screen.unmount()
}, 120_000)
