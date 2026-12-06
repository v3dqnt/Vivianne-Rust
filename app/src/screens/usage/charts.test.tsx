// A range with usage, drawn offscreen over stand-in figures.
import { expect, test } from 'bun:test'
import type { UsagePage } from '../../bridge'
import { mount } from '../../ui/harness'
import { page, standIn } from './standIn'
import { Usage } from './Usage'

const point = (label: string, processed: number, cached: number, cost: number, said: [string, string, string]) =>
  ({ label, processed, cached, cost, said: { processed: said[0], cached: said[1], cost: said[2] } })

test('a range with usage draws three graphs with their axes, says a day under the pointer, and lists the tables', async () => {
  const { calls } = standIn(() => page({
    quiet: false,
    points: [point('1 Dec', 12_000, 7_000, 0.5, ['12K', '7K', '$0.50']), point('2 Dec', 0, 0, 0, ['0', '0', '$0.00'])],
    axes: { tokens: [{ value: 20_000, label: '20K' }, { value: 0, label: '0' }], cost: [{ value: 1, label: '$1.00' }, { value: 0, label: '$0' }] },
    models: { headers: ['Model', 'Processed', 'Cost'], rows: [['sample-model', '12K', '$0.50']] },
    days: { headers: ['Day', 'Processed', 'Cost'], rows: [['1 Dec', '12K', '$0.50']] },
  }))
  const screen = await mount(<Usage calls={calls} />)
  for (const words of [
    'Tokens by day', 'Processed tokens, cache included.', '20K', '1 Dec',
    'Cached against processed', 'How much of each day was read from a cache.', 'Read from cache',
    'Cost by day', 'Estimated, in US dollars. Requests without a price count as nothing here.', '$1.00',
    'By model', 'sample-model', 'By day',
  ]) await screen.shows(words)
  expect(screen.said()).not.toContain('Nothing recorded in this range.')
  expect(screen.said()).not.toContain('Processed tokens: 12K')
  await screen.hover('tokens-0')
  await screen.shows('Processed tokens: 12K')
  await screen.hover('split-0')
  await screen.shows('Read from cache: 7K')
  await screen.hover('cost-0')
  await screen.shows('Estimated cost: $0.50')
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)
