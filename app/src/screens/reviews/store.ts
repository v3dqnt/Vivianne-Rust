// The Reviews page's state: the list of pull requests, the one picked, and what is being done to it.
import { pageMemory, type developer, type FindingItem, type Message, type repository, type MergeMessage, type PullDetail, type PullsPage, type ReviewPane, type Submission } from '../../bridge'
import { fingerprint, stillHeld, type Ticks } from '../../ui/diffFiles'
import { findingId } from '../../ui/findings'
import { createState } from '../../ui/state'
import { failedChecks, openFindings } from './merge'

/** What this page asks of a folder's repository. */
export type ReviewsRepository = Pick<
  ReturnType<typeof repository>,
  'pulls' | 'pull' | 'checkOut' | 'setPullOpen' | 'comment' | 'prepareMerge' | 'merge' | 'reviewPane' | 'startReview' | 'stopReview' | 'sendFindings' | 'explain'
>

/** What the page asks beyond the repository's reads; tests give a stand-in. */
export type ReviewsDeveloper = Pick<ReturnType<typeof developer>, 'handover' | 'submitReview'>

export type Memory = Pick<typeof pageMemory, 'get' | 'put'>

/** A comment on a line, held in the app until the review is submitted. */
export interface Pending {
  path: string
  line: number
  body: string
}

export type Tab = 'talk' | 'files'

export type Read<T> = { value: T } | { problem: string } | null

export interface ReviewsState {
  /** What the list is narrowed to: words in a title, number, branch or author. */
  search: string
  closed: boolean
  list: Read<PullsPage>
  /** Why the list could not be read again; the list read before stays on screen. */
  listProblem: string | null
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
  /** The files of the picked pull request that were viewed, with the fingerprint of the diff looked at. */
  viewed: Ticks
  /** Findings dismissed on the picked pull request, by id. */
  dismissed: string[]
  /** Line comments held for the picked pull request, and the commit they were written against. */
  pending: { head: string; comments: Pending[] }
  /** The box that shows what will be posted. */
  submit: { event: Submission['event']; body: string; busy: boolean; problem: string | null } | null
  /** A line the person is writing a comment on. */
  asking: { path: string; line: number; note: string } | null
  /** Narrows the files to paths with these words. */
  filter: string
  /** The file the Files tab is on. */
  current: string | null
}

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

const unpicked = { detail: null, open: {}, draft: '', pane: null, chosen: [], explanation: null, merging: null, said: null, problem: null, submit: null, asking: null, filter: '', current: null } as const

/** Line comments held at most for one pull request. */
const MOST_PENDING = 100

export function createReviewsStore(repo: ReviewsRepository, deliver: (thread: string, text: string) => Promise<void>, holder: { dev?: ReviewsDeveloper } = {}, memory: Memory = pageMemory, scope = 'local') {
  const mine = (suffix: string, number: number) => `${suffix} pull ${scope} ${number}`
  const loadPending = (number: number) => memory.get<ReviewsState['pending']>(mine('pending', number)) ?? { head: '', comments: [] }
  const state = createState<ReviewsState>({ ...unpicked, chosen: [], search: '', closed: false, list: null, listProblem: null, picked: null, tab: 'talk', busy: null, viewed: {}, dismissed: [], pending: { head: '', comments: [] } })
  const { get, change } = state
  let listAsked = 0
  let pickAsked = 0
  // What was read before, shown at once the next time while it is read again.
  const lists = new Map<boolean, NonNullable<ReviewsState['list']>>()
  const details = new Map<number, PullDetail>()

  async function readList() {
    const mineAsk = ++listAsked
    try {
      const closed = get().closed
      const value = await repo.pulls(closed)
      lists.set(closed, { value })
      if (mineAsk === listAsked) change({ list: { value }, listProblem: null })
    } catch (error) {
      if (mineAsk !== listAsked) return
      // What was read before stays on screen, with the reason it could not be read again.
      const had = get().list
      change(had && 'value' in had ? { listProblem: words(error) } : { list: { problem: words(error) } })
    }
  }

  /** Reads something of the picked pull request, and keeps it unless another has been picked since. */
  async function forPick<T>(read: () => Promise<T>, keep: (result: Read<T>) => void) {
    const asked = pickAsked
    try {
      const value = await read()
      if (asked === pickAsked) keep({ value })
    } catch (error) {
      if (asked === pickAsked) keep({ problem: words(error) })
    }
  }

  const readDetail = (number: number) =>
    forPick(() => repo.pull(number), detail => {
      if (detail && 'value' in detail) {
        details.set(number, detail.value)
        keepOnlyHeld(number, detail.value)
      }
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
    const asked = pickAsked
    change({ busy: label, problem: null, said: null })
    try {
      const said = await work(number)
      if (asked === pickAsked) {
        change({ said: said || null })
        await after(number)
      }
    } catch (error) {
      if (asked === pickAsked) change({ problem: words(error) })
    } finally {
      change({ busy: null })
    }
  }

  const merging = (next: Partial<NonNullable<ReviewsState['merging']>>) => {
    const now = get().merging
    if (now) change({ merging: { ...now, ...next } })
  }

  const reread = async (number: number) => void (await Promise.all([readDetail(number), readList()]))

  /** A viewed tick holds only while its file's diff is the one that was looked at. */
  function keepOnlyHeld(number: number, detail: PullDetail) {
    const prints = Object.fromEntries(detail.files.rows.filter(file => file.diff).map(file => [file.name, fingerprint(file.diff ?? '')]))
    const held = stillHeld(get().viewed, prints)
    if (Object.keys(held).length !== Object.keys(get().viewed).length) {
      memory.put(mine('viewed', number), held)
      change({ viewed: held })
    }
  }

  const keepPending = (next: ReviewsState['pending']) => {
    const number = get().picked
    if (number === null) return
    memory.put(mine('pending', number), next.comments.length === 0 ? null : next)
    change({ pending: next })
  }

  const submitting = (next: Partial<NonNullable<ReviewsState['submit']>>) => {
    const now = get().submit
    if (now) change({ submit: { ...now, ...next } })
  }

  async function compose(ask: Parameters<ReviewsDeveloper['handover']>[0]): Promise<Message | null> {
    if (!holder.dev) return null
    try {
      return await holder.dev.handover(ask)
    } catch (error) {
      change({ problem: words(error) })
      return null
    }
  }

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
      change({ ...unpicked, chosen: [], picked: number, tab: 'talk', detail: seen ? { value: seen } : null, viewed: memory.get<Ticks>(mine('viewed', number)) ?? {}, dismissed: memory.get<string[]>(mine('dismissed', number)) ?? [], pending: loadPending(number) })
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
      const asked = pickAsked
      merging({ busy: true, problem: null })
      try {
        const said = await repo.merge(number, box.headline, box.body, box.auto)
        if (asked !== pickAsked) return
        change({ merging: null, said })
        await reread(number)
      } catch (error) {
        if (asked === pickAsked) merging({ busy: false, problem: words(error) })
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
    // The files: find, step through, mark viewed.
    findFile: (filter: string) => change({ filter }),
    /** Opens the file after (or before) the current one, and closes the one left: the Files tab walks one file at a time. */
    step(names: readonly string[], by: 1 | -1) {
      const now = get().current
      const at = now === null ? -1 : names.indexOf(now)
      const next = names.length === 0 ? null : at < 0 ? (by === 1 ? names[0]! : names[names.length - 1]!) : names[Math.min(names.length - 1, Math.max(0, at + by))]!
      if (next !== null) change({ current: next, open: { [next]: true } })
    },
    toggleViewed(path: string, patch: string | null) {
      const number = get().picked
      if (number === null || !patch) return
      const mark = fingerprint(patch)
      const viewed = { ...get().viewed }
      if (viewed[path] === mark) delete viewed[path]
      else viewed[path] = mark
      memory.put(mine('viewed', number), viewed)
      change({ viewed })
    },

    // Findings on the diff.
    dismiss(id: string) {
      const number = get().picked
      if (number === null) return
      const dismissed = [...get().dismissed.filter(other => other !== id), id].slice(-200)
      memory.put(mine('dismissed', number), dismissed)
      change({ dismissed })
    },
    /** The message that takes the review's findings (those with these ids, or all that are open) to Vivianne. */
    async fixMessage(ids: readonly string[] | 'all'): Promise<Message | null> {
      const found = get().pane && 'value' in get().pane! ? (get().pane as { value: ReviewPane }).value.found : null
      const stands = openFindings(found, get().dismissed)
      const items: FindingItem[] = stands.filter(finding => ids === 'all' || ids.includes(findingId(finding))).map(({ severity, location, text }) => ({ severity, location, text }))
      if (!holder.dev || !found || items.length === 0) return null
      return compose({ kind: 'findings', subject: `pull request #${get().picked}`, reviewer: found.reviewer ?? 'another model', items })
    },
    /** The message that takes a failed check, with the end of its log, to Vivianne. */
    checkMessage(check: { id: number; name: string; conclusion: string; url: string }) {
      const number = get().picked
      if (number === null) return Promise.resolve(null)
      return compose({ kind: 'check', number, id: check.id, name: check.name, conclusion: check.conclusion, url: check.url })
    },
    /** The message that takes what a person wrote on the pull request to Vivianne. */
    saidMessage(who: string, text: string) {
      const number = get().picked
      return number === null ? Promise.resolve(null) : compose({ kind: 'said', place: `pull request #${number}`, who, text })
    },
    firstFailedCheck() {
      const detail = get().detail
      return detail && 'value' in detail ? failedChecks(detail.value)[0] ?? null : null
    },

    // A pending review.
    askLine: (path: string, line: number) => change({ asking: { path, line, note: '' } }),
    typeLine(note: string) {
      const asking = get().asking
      if (asking) change({ asking: { ...asking, note } })
    },
    cancelLine: () => change({ asking: null }),
    /** Holds the comment in the app. Nothing reaches GitHub until the review is submitted. */
    holdLine() {
      const { asking, pending, detail } = get()
      const head = detail && 'value' in detail ? detail.value.pull.sha : ''
      const note = asking?.note.trim()
      if (!asking || !note) return
      if (pending.comments.length >= MOST_PENDING) return void change({ problem: `A review holds at most ${MOST_PENDING} line comments. Submit it first.` })
      if (pending.comments.length > 0 && pending.head !== head) return void change({ problem: 'The pull request has new commits since you began this review. Submit or clear the review first.' })
      keepPending({ head, comments: [...pending.comments, { path: asking.path, line: asking.line, body: note }] })
      change({ asking: null, problem: null })
    },
    removePending(at: number) {
      const { pending } = get()
      keepPending({ ...pending, comments: pending.comments.filter((_, index) => index !== at) })
    },
    clearPending: () => keepPending({ head: '', comments: [] }),
    openSubmit: () => change({ submit: { event: 'comment', body: '', busy: false, problem: null } }),
    closeSubmit: () => change({ submit: null }),
    chooseEvent: (event: Submission['event']) => submitting({ event }),
    typeSummary: (body: string) => submitting({ body }),
    /** Posts the pending review. It runs only from the box that shows what will be posted. */
    async submitReview() {
      const box = get().submit
      const number = get().picked
      const { pending } = get()
      if (!box || !holder.dev || number === null || box.busy) return
      const asked = pickAsked
      submitting({ busy: true, problem: null })
      try {
        const said = await holder.dev.submitReview(number, { event: box.event, body: box.body, head: pending.head || (get().detail && 'value' in get().detail! ? (get().detail as { value: PullDetail }).value.pull.sha : ''), comments: pending.comments })
        if (asked !== pickAsked) return
        keepPending({ head: '', comments: [] })
        change({ submit: null, said })
        await reread(number)
      } catch (error) {
        if (asked === pickAsked) submitting({ busy: false, problem: words(error) })
      }
    },
    explain() {
      const number = get().picked
      if (number === null || get().busy) return
      change({ explanation: null, busy: 'Explaining' })
      void forPick(() => repo.explain(number), explanation => change({ explanation })).finally(() => change({ busy: null }))
    },
  }
}

export type ReviewsStore = ReturnType<typeof createReviewsStore>
