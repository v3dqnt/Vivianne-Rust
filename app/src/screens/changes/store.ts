// The Changes page's state for one folder: what Rust last found, what is picked, and the question or box that is open;
// and what the page does for a developer before a commit: a review of the files, findings to fix or dismiss, files
// viewed, a line asked about.
import { developer, history, pageMemory, suggestMessage, type FindingItem, type HistoryFile, type HistoryPick, type HistoryView, type Inspect, type Message, type WorkingPane } from '../../bridge'
import { stillHeld, type Ticks } from '../../ui/diffFiles'
import { findingId } from '../../ui/findings'
import { createState } from '../../ui/state'
import { outOfDate, standing } from './ready'

export type Lens = 'feed' | 'timeline'

/** What the page asks of the developer pieces; tests give a stand-in. */
export type Developer = Pick<ReturnType<typeof developer>, 'workingPane' | 'workingReview' | 'workingStop' | 'inspect' | 'handover'>

/** Where the page keeps what it remembers; tests give a stand-in. */
export type Memory = Pick<typeof pageMemory, 'get' | 'put'>

export interface ChangesState {
  /** How the history is shown: as the Feed's cards, or as the Timeline's rows. */
  lens: Lens
  view: HistoryView | null
  picked: HistoryPick | null
  diff: { patch: string } | { note: string } | null
  /** The rows that are open: `moment-<id>`, `commit-<hash>`, `pull-<number>`. Absent means closed. */
  open: Record<string, boolean>
  /** The files of the commits that have been opened. */
  files: Record<string, HistoryFile[]>
  /** The move that is running, in words. */
  busy: string | null
  problem: string | null
  discard: { title: string; detail: string; paths: string[] } | null
  commit: { title: string; body: string; writing: boolean; saving: boolean; error: string | null } | null
  /** Working files ticked to be reviewed; none ticked means all. */
  ticked: string[]
  /** The review of the uncommitted files, once one was asked for or has run. */
  pane: WorkingPane | null
  reviewProblem: string | null
  /** A fingerprint of each changed file's diff, and what should not be committed. */
  inspect: Inspect | null
  /** Files the person has viewed, by path, with the fingerprint of the diff they looked at. */
  viewed: Ticks
  /** Findings dismissed, by id. */
  dismissed: string[]
  /** Findings ticked to be fixed together, by id. */
  chosen: string[]
  /** Narrows the working files to paths with these words. */
  filter: string
  /** A line of the diff the person is asking about. */
  asking: { path: string; line: number; code: string; note: string } | null
}

export const keyOf = (pick: HistoryPick) =>
  pick.of === 'moment' ? `moment-${pick.moment}-${pick.path}` : pick.of === 'commit' ? `file-${pick.hash}-${pick.path}` : `work-${pick.path}`

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Dismissals kept at most. */
const MOST_DISMISSED = 200

export function createChangesStore(root: string, dev: Developer = developer(root), memory: Memory = pageMemory, current: () => string | null = () => null) {
  let currentThread = current
  const page = history(root)
  const viewedScope = `viewed changes ${root}`
  const dismissedScope = `dismissed changes ${root}`
  const state = createState<ChangesState>({
    lens: 'feed', view: null, picked: null, diff: null, open: {}, files: {}, busy: null, problem: null, discard: null, commit: null,
    ticked: [], pane: null, reviewProblem: null, inspect: null, chosen: [], filter: '', asking: null,
    viewed: memory.get<Ticks>(viewedScope) ?? {},
    dismissed: memory.get<string[]>(dismissedScope) ?? [],
  })
  const { get, change } = state
  let asked = 0
  let reading = false

  async function readDiff() {
    const pick = get().picked
    const mine = ++asked
    if (!pick) return
    try {
      const patch = await page.diff(pick)
      if (mine === asked) change({ diff: { patch } })
    } catch (error) {
      if (mine === asked) change({ diff: { note: words(error) } })
    }
  }

  async function readPane() {
    try {
      change({ pane: await dev.workingPane(), reviewProblem: null })
    } catch (error) {
      change({ reviewProblem: words(error) })
    }
  }

  /** Fingerprints and the scan, read when the changes changed: one `git diff`, never on every tick. */
  async function readInspect() {
    try {
      const inspect = await dev.inspect()
      const held = stillHeld(get().viewed, inspect.marks)
      const same = Object.keys(held).length === Object.keys(get().viewed).length
      if (!same) memory.put(viewedScope, held)
      // Read again every tick while a review is held against the files; nothing is redrawn when nothing changed.
      if (same && JSON.stringify(inspect) === JSON.stringify(get().inspect)) return
      change({ inspect, viewed: held })
    } catch {
      // The strip has less to say; the page works.
    }
  }

  /** The picked working-tree file follows the tree: read again when it changed, dropped when it has nothing left. */
  function follow(before: HistoryView | null, now: HistoryView) {
    const pick = get().picked
    if (!pick || pick.of === 'commit') return
    if (pick.of === 'moment') return void readDiff()
    const file = (view: HistoryView | null) => JSON.stringify(view?.work.find(f => f.path === pick.path))
    if (!file(now)) change({ picked: null, diff: null })
    else if (file(before) !== file(now)) void readDiff()
  }

  /** Looks again. Ticks that arrive while one is running are dropped. */
  async function refresh(again = false) {
    if (reading && !again) return
    reading = true
    try {
      if (await page.refresh()) {
        const before = get().view
        const view = page.view()
        const open = { ...get().open }
        // The first moment is opened, so the page does not start closed.
        const newest = view.rows.find(row => row.kind === 'moment')
        if (!before && newest?.kind === 'moment') open[`moment-${newest.id}`] = true
        for (const row of view.rows) if (row.kind === 'pull') open[`pull-${row.number}`] ??= row.openByDefault
        const ticked = get().ticked.filter(path => view.work.some(file => file.path === path))
        change({ view, open, ticked })
        follow(before, view)
        void readInspect()
        if (get().pane?.running) void readPane()
      }
      else {
        // A review under way is looked at as often as the page looks at git: no faster.
        if (get().pane?.running) await readPane()
        // A file edited without its counts changing leaves git's picture as it was, so while a review or a tick is
        // held against the files, their fingerprints are read again.
        if (get().pane?.found || Object.keys(get().viewed).length > 0) void readInspect()
      }
    } catch (error) {
      change({ problem: words(error) })
    } finally {
      reading = false
    }
  }

  let moves = Promise.resolve()
  let waiting = 0

  /** Git takes one move at a time: a press made while one runs waits its turn. */
  function move(label: string, kind: 'stage' | 'unstage' | 'discard', paths: string[]) {
    if (paths.length === 0) return moves
    waiting++
    moves = moves.then(async () => {
      change({ busy: label, problem: null })
      try {
        await page.move(kind, paths)
      } catch (error) {
        change({ problem: words(error) })
      }
      // Read now rather than at the next tick.
      await refresh(true)
      if (--waiting === 0) change({ busy: null })
    })
    return moves
  }

  const box = (next: Partial<NonNullable<ChangesState['commit']>>) => {
    const commit = get().commit
    if (commit) change({ commit: { ...commit, ...next } })
  }

  const keepViewed = (viewed: Ticks) => {
    memory.put(viewedScope, viewed)
    change({ viewed })
  }

  /** The findings that still stand, as the page lists them: not dismissed, and their file not edited since. */
  const open_ = () => {
    const { pane, dismissed, inspect } = get()
    return standing(pane?.found ?? null, dismissed, outOfDate(pane, inspect))
  }

  return {
    ...state,
    refresh,
    readPane,
    /** Which thread a review is charged to, asked again at each press. */
    setCurrent(next: () => string | null) {
      currentThread = next
    },
    show: (lens: Lens) => change({ lens }),
    pick(picked: HistoryPick) {
      change({ picked, diff: null, asking: null })
      void readDiff()
    },
    toggle(key: string) {
      change({ open: { ...get().open, [key]: !get().open[key] } })
    },
    async toggleCommit(hash: string) {
      const key = `commit-${hash}`
      change({ open: { ...get().open, [key]: !get().open[key] } })
      if (!get().open[key] || get().files[hash]) return
      try {
        change({ files: { ...get().files, [hash]: await page.commitFiles(hash) } })
      } catch (error) {
        change({ problem: words(error) })
      }
    },
    stage: (paths: string[]) => move('Staging', 'stage', paths),
    unstage: (paths: string[]) => move('Unstaging', 'unstage', paths),
    askDiscard(paths: string[]) {
      change({ discard: page.discardQuestion(paths) })
    },
    answerDiscard(yes: boolean) {
      const question = get().discard
      change({ discard: null })
      if (yes && question) void move('Discarding', 'discard', question.paths)
    },
    openCommit: () => change({ commit: { title: '', body: '', writing: false, saving: false, error: null } }),
    closeCommit: () => change({ commit: null }),
    typeTitle: (title: string) => box({ title }),
    typeBody: (body: string) => box({ body }),
    /** Asks the model for a message written from the changes. */
    async writeMessage() {
      if (get().commit?.writing) return
      box({ writing: true, error: null })
      try {
        const { title, body } = await suggestMessage(root)
        box({ title, body, writing: false })
      } catch (error) {
        box({ writing: false, error: words(error) })
      }
    },
    async saveCommit() {
      const commit = get().commit
      if (!commit || commit.saving) return
      box({ saving: true, error: null })
      try {
        const body = commit.body.trim()
        await page.commit(body ? `${commit.title.trim()}\n\n${body}` : commit.title.trim())
        change({ commit: null })
      } catch (error) {
        box({ saving: false, error: words(error) })
      }
      await refresh(true)
    },

    // Review before a commit.
    find: (filter: string) => change({ filter }),
    tickFile(path: string) {
      const { ticked } = get()
      change({ ticked: ticked.includes(path) ? ticked.filter(other => other !== path) : [...ticked, path] })
    },
    tickAll: (paths: string[]) => change({ ticked: paths }),
    /** Asks the reviewer chosen in Settings to read the ticked files, or all of them. A model is asked only here. */
    async startReview() {
      if (get().pane?.running) return
      change({ reviewProblem: null })
      try {
        await dev.workingReview(get().ticked, currentThread())
        await readPane()
      } catch (error) {
        change({ reviewProblem: words(error) })
      }
    },
    async stopReview() {
      try {
        await dev.workingStop()
        await readPane()
      } catch (error) {
        change({ reviewProblem: words(error) })
      }
    },
    /** Looks at what the review says, for the first time the page is open. */
    readReview: readPane,
    dismiss(id: string) {
      const dismissed = [...get().dismissed.filter(other => other !== id), id].slice(-MOST_DISMISSED)
      memory.put(dismissedScope, dismissed)
      change({ dismissed, chosen: get().chosen.filter(other => other !== id) })
    },
    tickFinding(id: string) {
      const { chosen } = get()
      change({ chosen: chosen.includes(id) ? chosen.filter(other => other !== id) : [...chosen, id] })
    },
    /** The message that takes findings to Vivianne: the ones with these ids, or all that still stand. */
    async fixMessage(ids: readonly string[] | 'all'): Promise<Message | null> {
      const { pane } = get()
      const found = pane?.found
      if (!found) return null
      const stands = new Set(open_().map(entry => entry.id))
      const items: FindingItem[] = found.findings
        .filter(finding => stands.has(findingId(finding)) && (ids === 'all' || ids.includes(findingId(finding))))
        .map(({ severity, location, text }) => ({ severity, location, text }))
      if (items.length === 0) {
        change({ reviewProblem: 'There is no open finding to send.' })
        return null
      }
      try {
        return await dev.handover({ kind: 'findings', subject: 'the uncommitted changes', reviewer: found.reviewer ?? 'another model', items })
      } catch (error) {
        change({ reviewProblem: words(error) })
        return null
      }
    },

    // Viewed.
    toggleViewed(path: string) {
      const mark = get().inspect?.marks[path]
      if (mark === undefined) return
      const { viewed } = get()
      const next = { ...viewed }
      if (viewed[path] === mark) delete next[path]
      else next[path] = mark
      keepViewed(next)
    },

    // Ask about a line.
    askAbout: (path: string, line: number, code: string) => change({ asking: { path, line, code, note: '' } }),
    typeNote(note: string) {
      const asking = get().asking
      if (asking) change({ asking: { ...asking, note } })
    },
    cancelAsk: () => change({ asking: null }),
    /** The message for the line asked about; the note stays until it is sent. */
    async askMessage(): Promise<Message | null> {
      const asking = get().asking
      if (!asking) return null
      try {
        return await dev.handover({ kind: 'line', path: asking.path, line: asking.line, code: asking.code, note: asking.note })
      } catch (error) {
        change({ reviewProblem: words(error) })
        return null
      }
    },
    sent: () => change({ asking: null, chosen: [] }),
  }
}

export type ChangesStore = ReturnType<typeof createChangesStore>
