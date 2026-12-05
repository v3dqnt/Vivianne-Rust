// The year's heatmap, drawn offscreen over stand-in figures: its months, a day under the pointer, and the three ways
// of colouring it.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { page, standIn } from './standIn'
import { Usage } from './Usage'

const day = (date: string, value: number, tip: string) => ({ date, requests: value, tokens: value, value, tip })

test('the year names its months, says a day under the pointer, and is coloured three ways', async () => {
  const days = Array.from({ length: 14 }, (_, at) => day(`2026-11-${at + 10}`, 0, `2026-11-${at + 10}: no activity`))
  days[3] = day('2026-11-13', 5, '2026-11-13: 5 requests, 1,200 tokens processed')
  const { calls, asked } = standIn(() => page({ year: { figures: [{ label: 'Longest streak', value: '4 days' }], days, most: 5, months: [{ week: 0, name: 'Nov' }, { week: 40, name: 'Aug' }] } }))
  const screen = await mount(<Usage calls={calls} />)
  for (const words of ['Longest streak', '4 days', 'Nov', 'Aug', 'Daily', 'Weekly', 'Cumulative']) await screen.shows(words)
  expect(screen.said()).not.toContain('tokens processed')
  await screen.hover('day-2026-11-13')
  await screen.shows('2026-11-13: 5 requests, 1,200 tokens processed')
  // A day above, which the words floating under the last one do not cover.
  await screen.hover('day-2026-11-11')
  await screen.shows('2026-11-11: no activity')
  await screen.press('mode-weekly')
  await screen.until(() => asked.at(-1)?.mode === 'weekly')
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)
