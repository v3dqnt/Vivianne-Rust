// The Changes page's state for one folder: what Rust last found, what is picked, and the question or box that is open.
import { history, suggestMessage, type HistoryFile, type HistoryPick, type HistoryView } from '../../bridge'
import { createState } from '../../ui/state'

export type Lens = 'feed' | 'timeline'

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
}

export const keyOf = (pick: HistoryPick) =>
  pick.of === 'moment' ? `moment-${pick.moment}-${pick.path}` : pick.of === 'commit' ? `file-${pick.hash}-${pick.path}` : `work-${pick.path}`

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

export function createChangesStore(root: string) {
  const page = history(root)
  const state = createState<ChangesState>({ lens: 'feed', view: null, picked: null, diff: null, open: {}, files: {}, busy: null, problem: null, discard: null, commit: null })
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
        change({ view, open })
        follow(before, view)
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

  return {
    ...state,
    refresh,
    show: (lens: Lens) => change({ lens }),
    pick(picked: HistoryPick) {
      change({ picked, diff: null })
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
  }
}

export type ChangesStore = ReturnType<typeof createChangesStore>
