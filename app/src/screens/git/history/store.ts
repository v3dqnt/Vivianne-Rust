// The History page's state for one folder: which commits are shown, the one picked, and the file read from it. The rows
// stay in Rust; the page asks for the ones in sight.
import type { GitDetails, GitExtent, GitHistory, GitListed, GitPatch, GitRef, GitScope } from '../../../bridge'
import { createState } from '../../../ui/state'

/** A key held down passes over commits quicker than git can read them: only one that is rested on is read. */
const REST = 60

export interface HistoryState {
  /** None until the first reading. */
  extent: GitExtent | null
  problem: string | null
  scope: GitScope
  listed: GitListed[]
  typed: string
  /** Older commits are being read. */
  older: boolean
  picked: string | null
  details: GitDetails | null
  /** Why the picked commit could not be read. */
  detailsProblem: string | null
  /** Which parent a merge is compared with. */
  against: number
  containing: GitRef[] | null
  file: string | null
  patch: GitPatch | null
  patchProblem: string | null
  whole: boolean
  ignoreSpace: boolean
  /** Long lines break; else the diff scrolls sideways, and quicker. */
  wrap: boolean
}

const NOTHING = { details: null, detailsProblem: null, against: 0, containing: null, file: null, patch: null, patchProblem: null, whole: false } as const

export const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** `rest` is how long a commit is rested on before it is read; tests give none. */
export function createHistoryStore(git: GitHistory, rest = REST) {
  const state = createState<HistoryState>({ extent: null, problem: null, scope: { of: 'all' }, listed: [], typed: '', older: false, picked: null, ignoreSpace: false, wrap: false, ...NOTHING })
  const { get, change } = state
  let looking = false
  let resting: ReturnType<typeof setTimeout> | undefined

  /** Runs one reading of the list, keeping what is shown when it fails. */
  const read = async (reading: Promise<GitExtent>) => {
    try {
      const extent = await reading
      const now = get().extent
      const same = now && now.version === extent.version && now.shown === extent.shown && now.loaded === extent.loaded && now.ended === extent.ended
      if (!same || get().problem) change({ extent, problem: null })
      return extent
    } catch (error) {
      change({ problem: words(error) })
      return null
    }
  }

  const readPatch = async () => {
    const { picked, details, file: path, whole, ignoreSpace, against } = get()
    const file = details?.files.find(one => one.path === path)
    if (!picked || !details || !file) return
    // Answers come back in any order; one for a file no longer shown is dropped.
    const still = () => get().picked === picked && get().file === path && get().whole === whole && get().ignoreSpace === ignoreSpace && get().against === against
    try {
      const patch = await git.patch({ oid: picked, path: file.path, from: file.from, parent: against > 0 ? details.parents[against] : null, whole, ignoreSpace })
      if (still()) change({ patch, patchProblem: null })
    } catch (error) {
      if (still()) change({ patch: null, patchProblem: words(error) })
    }
  }

  const readDetails = async (oid: string, against: number) => {
    const still = () => get().picked === oid && get().against === against
    try {
      const details = await git.details(oid, against)
      if (!still()) return
      change({ details, detailsProblem: null, file: details.files[0]?.path ?? null, patch: null, patchProblem: null })
      await readPatch()
    } catch (error) {
      if (still()) change({ detailsProblem: words(error) })
    }
  }

  const store = {
    ...state,
    rows: git.rows,
    place: git.place,
    /** The first reading; nothing when it was already read. */
    async start() {
      if (!get().extent) await read(git.open(get().scope))
    },
    /** Looks whether anything moved. One look at a time. */
    async look() {
      if (looking) return
      looking = true
      try {
        const before = get().extent?.version
        const first = get().listed.length === 0
        const extent = await read(git.refresh())
        if (extent && (first || extent.version !== before)) change({ listed: git.listed() })
      } finally {
        looking = false
      }
    },
    async older() {
      const { extent, older } = get()
      if (older || !extent || extent.ended) return
      change({ older: true })
      await read(git.more())
      change({ older: false })
    },
    async show(scope: GitScope) {
      change({ scope })
      await read(git.open(scope))
    },
    async search(typed: string) {
      change({ typed })
      const extent = await git.search(typed)
      // Only the last words typed count.
      if (get().typed === typed) change({ extent })
    },
    pick(oid: string | null) {
      if (oid === get().picked) return
      clearTimeout(resting)
      change({ picked: oid, ...NOTHING })
      if (!oid) return
      if (rest === 0) void readDetails(oid, 0)
      else resting = setTimeout(() => void readDetails(oid, 0), rest)
    },
    /** The next or previous row, or the first. */
    step(by: 1 | -1) {
      const { picked, extent } = get()
      if (!extent?.shown) return
      const at = picked ? git.place(picked) : null
      const next = at === null ? 0 : Math.min(extent.shown - 1, Math.max(0, at + by))
      const row = git.rows(next, 1)[0]
      if (row) store.pick(row.oid)
    },
    compare(against: number) {
      const oid = get().picked
      if (!oid) return
      change({ ...NOTHING, against })
      void readDetails(oid, against)
    },
    async contains() {
      const oid = get().picked
      if (!oid) return
      try {
        const containing = await git.containing(oid)
        if (get().picked === oid) change({ containing })
      } catch (error) {
        if (get().picked === oid) change({ detailsProblem: words(error) })
      }
    },
    open(file: string) {
      if (file === get().file) return
      change({ file, patch: null, patchProblem: null, whole: false })
      void readPatch()
    },
    toggle(option: 'whole' | 'ignoreSpace' | 'wrap') {
      change({ [option]: !get()[option] })
      if (option !== 'wrap') void readPatch()
    },
  }
  return store
}

export type HistoryStore = ReturnType<typeof createHistoryStore>
