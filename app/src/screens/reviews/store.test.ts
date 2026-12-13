// The Reviews page's state: what was read before shows at once, and is read again behind it.
import { expect, test } from 'bun:test'
import type { PullDetail } from '../../bridge'
import { createReviewsStore, type ReviewsRepository } from './store'

/** A repository whose answers wait until `answer` is called, so a test sees what shows before they come. */
function slowRepository() {
  const waiting: (() => void)[] = []
  const later = <T,>(value: T) => new Promise<T>(done => waiting.push(() => done(value)))
  const rows = (closed: boolean) => ({ rows: [{ number: closed ? 2 : 1, title: closed ? 'old' : 'new' }], capped: false })
  const repo = {
    pulls: (closed: boolean) => later(rows(closed)),
    pull: (number: number) => later({ pull: { number, title: `pull ${number}`, sha: 'abc' } } as unknown as PullDetail),
    reviewPane: () => later(null),
  } as unknown as ReviewsRepository
  const answer = async () => {
    while (waiting.length) waiting.shift()!()
    await new Promise(done => setTimeout(done, 0))
  }
  return { repo, answer }
}

test('a list or a pull request seen before shows at once while it is read again', async () => {
  const { repo, answer } = slowRepository()
  const store = createReviewsStore(repo, async () => {})
  void store.readList()
  await answer()
  store.showClosed(true)
  await answer()
  store.showClosed(false)
  expect(store.get().list).toEqual({ value: { rows: [{ number: 1, title: 'new' }], capped: false } } as never)

  store.pick(1)
  await answer()
  await answer()
  store.pick(2)
  store.pick(1)
  const shown = store.get().detail
  expect(shown && 'value' in shown ? shown.value.pull.title : null).toBe('pull 1')
})
