// The Reviews page's state: the list of pull requests, the one picked, and what is being done to it.
import type { repository, MergeMessage, PullDetail, PullRow, ReviewPane } from '../../bridge'
import { createState } from '../../ui/state'

/** What this page asks of a folder's repository. */
export type ReviewsRepository = Pick<
  ReturnType<typeof repository>,
  'pulls' | 'pull' | 'checkOut' | 'setPullOpen' | 'comment' | 'prepareMerge' | 'merge' | 'reviewPane' | 'startReview' | 'stopReview' | 'sendFindings' | 'explain'
>

export type Tab = 'talk' | 'files'

export type Read<T> = { value: T } | { problem: string } | null

export interface ReviewsState {
  /** What the list is narrowed to: words in a title, number, branch or author. */
  search: string
  closed: boolean
  list: Read<{ rows: PullRow[]; capped: boolean }>
  picked: number | null
  detail: Read<PullDetail>
  tab: Tab
  /** The files whose diff is open. */
  open: Record<string, boolean>
  draft: string
  pane: Read<ReviewPane>
  /** The findings ticked to be sent, by their place in the list. */
  chosen: number[]
  explanation: Read<string>
  merging: { auto: boolean; message: Read<MergeMessage>; headline: string; body: string; busy: boolean; problem: string | null } | null
  /** The action that is running, in words. */
  busy: string | null
  /** What the last action answered. */
  said: string | null
  problem: string | null
}

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

const unpicked = { detail: null, open: {}, draft: '', pane: null, chosen: [], explanation: null, merging: null, said: null, problem: null } as const

export function createReviewsStore(repo: ReviewsRepository, deliver: (thread: string, text: string) => Promise<void>) {
  const state = createState<ReviewsState>({ ...unpicked, chosen: [], search: '', closed: false, list: null, picked: null, tab: 'talk', busy: null })
  const { get, change } = state
  let listAsked = 0
  let pickAsked = 0
  // What was read before, shown at once the next time while it is read again.
  const lists = new Map<boolean, NonNullable<ReviewsState['list']>>()
  const details = new Map<number, PullDetail>()

  async function readList() {
    const mine = ++listAsked
    try {
      const closed = get().closed
      const value = await repo.pulls(closed)
      lists.set(closed, { value })
      if (mine === listAsked) change({ list: { value } })
    } catch (error) {
      if (mine === listAsked) change({ list: { problem: words(error) } })
    }
  }

  /** Reads something of the picked pull request, and keeps it unless another has been picked since. */
  async function forPick<T>(read: () => Promise<T>, keep: (result: Read<T>) => void) {
    const mine = pickAsked
    try {
      const value = await read()
      if (mine === pickAsked) keep({ value })
    } catch (error) {
      if (mine === pickAsked) keep({ problem: words(error) })
    }
  }

  const readDetail = (number: number) =>
    forPick(() => repo.pull(number), detail => {
      if (detail && 'value' in detail) details.set(number, detail.value)
      // A read that failed leaves what was shown before.
      if (detail && 'value' in detail || !details.has(number)) change({ detail })
    })

  function readPane() {
    const { picked, detail } = get()
    if (picked === null || !detail || !('value' in detail)) return Promise.resolve()
    return forPick(() => repo.reviewPane(picked, detail.value.pull.sha), pane => change({ pane }))
  }

  /** Does one thing to the picked pull request, and says how it went. */
  async function act(label: string, work: (number: number) => Promise<string | void>, after: (number: number) => Promise<unknown> = async () => {}) {
    const number = get().picked
    if (number === null || get().busy) return
    const mine = pickAsked
    change({ busy: label, problem: null, said: null })
    try {
      const said = await work(number)
      if (mine === pickAsked) {
        change({ said: said || null })
        await after(number)
      }
    } catch (error) {
      if (mine === pickAsked) change({ problem: words(error) })
    } finally {
      change({ busy: null })
    }
  }

  const merging = (next: Partial<NonNullable<ReviewsState['merging']>>) => {
    const now = get().merging
    if (now) change({ merging: { ...now, ...next } })
  }

  const reread = async (number: number) => void (await Promise.all([readDetail(number), readList()]))

  return {
    ...state,
    readList,
    readPane,
    find: (search: string) => change({ search }),
    showClosed(closed: boolean) {
      change({ closed, list: lists.get(closed) ?? null })
      void readList()
    },
    pick(number: number) {
      pickAsked++
      const seen = details.get(number)
      change({ ...unpicked, chosen: [], picked: number, tab: 'talk', detail: seen ? { value: seen } : null })
      void readDetail(number).then(readPane)
    },
    show(tab: Tab) {
      change({ tab })
    },
    toggleFile: (name: string) => change({ open: { ...get().open, [name]: !get().open[name] } }),
    type: (draft: string) => change({ draft }),
    comment() {
      const text = get().draft.trim()
      if (!text) return
      void act('Commenting', async number => {
        await repo.comment(number, text)
        change({ draft: '' })
      }, readDetail)
    },
    checkOut: (branch: string) => void act('Checking out', number => repo.checkOut(branch, number)),
    setOpen: (open: boolean) => void act(open ? 'Reopening' : 'Closing', number => repo.setPullOpen(number, open), reread),
    openMerge(auto: boolean) {
      const number = get().picked
      if (number === null) return
      change({ merging: { auto, message: null, headline: '', body: '', busy: false, problem: null } })
      void forPick(() => repo.prepareMerge(number), message => {
        merging(message && 'value' in message ? { message, headline: message.value.headline, body: message.value.body } : { message })
      })
    },
    closeMerge: () => change({ merging: null }),
    typeHeadline: (headline: string) => merging({ headline }),
    typeBody: (body: string) => merging({ body }),
    /** A merge cannot be undone: this runs only from the box that shows its message. */
    async merge() {
      const box = get().merging
      const number = get().picked
      if (!box || number === null || box.busy || !box.message || !('value' in box.message)) return
      const mine = pickAsked
      merging({ busy: true, problem: null })
      try {
        const said = await repo.merge(number, box.headline, box.body, box.auto)
        if (mine !== pickAsked) return
        change({ merging: null, said })
        await reread(number)
      } catch (error) {
        if (mine === pickAsked) merging({ busy: false, problem: words(error) })
      }
    },
    startReview: () => void act('Starting the review', number => repo.startReview(number), readPane),
    stopReview: () => void act('Stopping the review', number => repo.stopReview(number), readPane),
    tick(at: number) {
      const chosen = get().chosen
      change({ chosen: chosen.includes(at) ? chosen.filter(other => other !== at) : [...chosen, at] })
    },
    sendFindings: () =>
      void act('Sending', async number => {
        const handover = await repo.sendFindings(number, [...get().chosen].sort((a, b) => a - b))
        await deliver(handover.thread, handover.text)
        change({ chosen: [] })
        return handover.said
      }),
    explain() {
      const number = get().picked
      if (number === null || get().busy) return
      change({ explanation: null, busy: 'Explaining' })
      void forPick(() => repo.explain(number), explanation => change({ explanation })).finally(() => change({ busy: null }))
    },
  }
}

export type ReviewsStore = ReturnType<typeof createReviewsStore>
