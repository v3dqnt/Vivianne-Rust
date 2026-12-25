// The Issues page's state: the list and how it is found (search, filters, grouping, order), the picked issue and what
// is done to it in place, a new issue's draft, several issues picked for one move, and Linear's.
import { copyText, pageMemory, type developer, type IssueDetail, type IssueEdit, type IssueRow, type IssuesPage, type LinearAssigned, type Message, type repository } from '../../bridge'
import { createState } from '../../ui/state'
import { NO_FILTERS, priorityLabel, type Filters, type GroupBy, type SortBy } from './query'

export type IssuesRepository = Pick<ReturnType<typeof repository>, 'issues' | 'issue' | 'createIssue' | 'setIssueOpen' | 'comment'>
export type IssuesDeveloper = Pick<ReturnType<typeof developer>, 'handover' | 'createIssueWith' | 'editIssue' | 'labels' | 'assignable' | 'makeLabel' | 'branchName' | 'startBranch'>
export type Linear = { connected: () => Promise<boolean>; assigned: () => Promise<LinearAssigned> }
export type Memory = Pick<typeof pageMemory, 'get' | 'put'>

export type Read<T> = { value: T } | { problem: string } | null

export interface Draft {
  title: string
  body: string
  labels: string[]
  assignees: string[]
}

const EMPTY: Draft = { title: '', body: '', labels: [], assignees: [] }

export type Bulk = { kind: 'close' | 'label' | 'assign'; value: string; busy: boolean; problem: string | null; done: number } | null

export interface IssuesState {
  closed: boolean
  view: 'list' | 'board'
  filters: Filters
  group: GroupBy
  sort: SortBy
  list: Read<IssuesPage>
  /** Why the list could not be read again; the list read before stays on screen. */
  listProblem: string | null
  /** The other tab's list (closed when Open is showing), read for the board so it can fill its Done column. */
  other: Read<IssuesPage>
  picked: number | null
  detail: Read<IssueDetail>
  /** The repository's labels and the people who can be assigned, read when something needs them. */
  labels: string[]
  people: string[]
  said: string | null
  problem: string | null
  busy: string | null
  /** A new issue being written, and whether its box is open. */
  draft: Draft
  drafting: { busy: boolean; problem: string | null } | null
  /** The title and description of the picked issue while they are edited. */
  editing: { title: string; body: string } | null
  /** Issues picked for one move. */
  selecting: boolean
  chosen: number[]
  bulk: Bulk
  linear: Read<LinearAssigned | null>
}

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** What the page can ask beyond the repository's reads. It is set again at each draw, so a store made before the page (by reading ahead) has them when a button is pressed. */
export interface Holder {
  dev?: IssuesDeveloper
  linear?: Linear
}

export function createIssuesStore(repo: IssuesRepository, holder: Holder = {}, memory: Memory = pageMemory, scope = 'local') {
  const viewScope = `issues view ${scope}`
  const draftScope = `draft issue ${scope}`
  const saved = memory.get<Partial<Pick<IssuesState, 'view' | 'group' | 'sort'>>>(viewScope) ?? {}
  const state = createState<IssuesState>({
    closed: false, view: saved.view === 'board' ? 'board' : 'list', filters: NO_FILTERS, group: saved.group ?? 'none', sort: saved.sort ?? 'updated',
    list: null, listProblem: null, other: null, picked: null, detail: null, labels: [], people: [], said: null, problem: null, busy: null,
    draft: { ...EMPTY, ...(memory.get<Draft>(draftScope) ?? {}) }, drafting: null, editing: null, selecting: false, chosen: [], bulk: null, linear: null,
  })
  const { get, change } = state
  let listAsked = 0
  let pickAsked = 0
  const lists = new Map<boolean, NonNullable<IssuesState['list']>>()
  const details = new Map<number, IssueDetail>()

  const keepView = () => {
    const { view, group, sort } = get()
    memory.put(viewScope, { view, group, sort })
  }

  async function readList() {
    const mine = ++listAsked
    try {
      const closed = get().closed
      const value = await repo.issues(closed)
      lists.set(closed, { value })
      if (mine === listAsked) change({ list: { value }, listProblem: null })
    } catch (error) {
      if (mine !== listAsked) return
      // What was read before stays on screen, with the reason it could not be read again.
      const had = get().list
      change(had && 'value' in had ? { listProblem: words(error) } : { list: { problem: words(error) } })
    }
  }

  /** The board shows open and closed issues together, so it reads the list the tab is not showing. */
  async function readOther() {
    try {
      change({ other: { value: await repo.issues(!get().closed) } })
    } catch (error) {
      change({ other: { problem: words(error) } })
    }
  }

  async function readDetail(number: number) {
    const asked = pickAsked
    try {
      const value = await repo.issue(number)
      details.set(number, value)
      if (asked === pickAsked) change({ detail: { value } })
    } catch (error) {
      if (asked === pickAsked && !details.has(number)) change({ detail: { problem: words(error) } })
    }
  }

  /** Reads what labels and people there are, once, when an edit or a new issue needs them. */
  async function readChoices() {
    if (!holder.dev || get().labels.length > 0 || get().people.length > 0) return
    try {
      const [labels, people] = await Promise.all([holder.dev.labels(), holder.dev.assignable()])
      change({ labels: labels.map(label => label.name), people })
    } catch (error) {
      change({ problem: words(error) })
    }
  }

  async function readLinear() {
    if (!holder.linear) return
    try {
      change({ linear: { value: (await holder.linear.connected()) ? await holder.linear.assigned() : null } })
    } catch (error) {
      change({ linear: { problem: words(error) } })
    }
  }

  /** Does one thing to the picked issue and says how it went. */
  async function act(label: string, work: (number: number) => Promise<string | void>) {
    const number = get().picked
    if (number === null || get().busy) return
    change({ busy: label, problem: null, said: null })
    try {
      const said = await work(number)
      change({ said: said || null })
      await Promise.all([readDetail(number), readList()])
    } catch (error) {
      change({ problem: words(error) })
    } finally {
      change({ busy: null })
    }
  }

  const keepDraft = (draft: Draft) => {
    memory.put(draftScope, draft.title || draft.body || draft.labels.length || draft.assignees.length ? draft : null)
    change({ draft })
  }

  const compose = async (ask: Parameters<IssuesDeveloper['handover']>[0]): Promise<Message | null> => {
    if (!holder.dev) return null
    try {
      return await holder.dev.handover(ask)
    } catch (error) {
      change({ problem: words(error) })
      return null
    }
  }

  const rowOf = (number: number): IssueRow | null => {
    const list = get().list
    return (list && 'value' in list ? list.value.rows.find(row => row.number === number) : null) ?? details.get(number)?.row ?? null
  }

  function pick(number: number | null) {
    pickAsked++
    if (number === null) return void change({ picked: null, detail: null, editing: null, said: null, problem: null })
    const seen = details.get(number)
    change({ picked: number, detail: seen ? { value: seen } : null, editing: null, said: null, problem: null })
    void readDetail(number)
    void readChoices()
  }

  /** Changes the picked issue's labels or assignees at once, on a press. */
  function setFields(edit: IssueEdit, said: string) {
    const dev = holder.dev
    if (!dev) return
    void act('Saving', async number => {
      await dev.editIssue(number, edit)
      return said
    })
  }

  /** The branch name for the picked issue, built by Rust from its number and title. */
  function branchName(): string | null {
    const picked = get().picked
    const row = picked === null ? null : rowOf(picked)
    return row && holder.dev ? holder.dev.branchName(row.number, row.title) : null
  }

  return {
    ...state,
    readList,
    readLinear,
    pick,
    setFields,
    branchName,
    showClosed(closed: boolean) {
      change({ closed, list: lists.get(closed) ?? null, other: null, chosen: [] })
      void readList()
      if (get().view === 'board') void readOther()
    },
    setView(view: IssuesState['view']) {
      change({ view })
      keepView()
      if (view === 'board') void readOther()
    },
    readOther,
    setGroup(group: GroupBy) {
      change({ group })
      keepView()
    },
    setSort(sort: SortBy) {
      change({ sort })
      keepView()
    },
    filter: (next: Partial<Filters>) => change({ filters: { ...get().filters, ...next } }),
    clearFilters: () => change({ filters: NO_FILTERS }),

    // Editing in place.
    startEdit() {
      const detail = get().detail
      if (detail && 'value' in detail) change({ editing: { title: detail.value.row.title, body: detail.value.body } })
    },
    typeTitle(title: string) {
      const editing = get().editing
      if (editing) change({ editing: { ...editing, title } })
    },
    typeBody(body: string) {
      const editing = get().editing
      if (editing) change({ editing: { ...editing, body } })
    },
    cancelEdit: () => change({ editing: null }),
    saveEdit() {
      const editing = get().editing
      const dev = holder.dev
      if (!editing || !dev) return
      void act('Saving', async number => {
        await dev.editIssue(number, { title: editing.title, body: editing.body })
        change({ editing: null })
      })
    },
    /** A priority is a label like `priority: high`; one that the repository lacks is made only when this is pressed for it. */
    setPriority(word: string | null, current: readonly string[]) {
      const rest = current.filter(name => !/^priority\s*[:/-]/i.test(name))
      const next = word ? [...rest, priorityLabel(word)] : rest
      setFields({ labels: next }, word ? `Priority set to ${word}.` : 'Priority taken off.')
    },
    makePriorityLabel(word: string) {
      const dev = holder.dev
      if (!dev) return
      void (async () => {
        change({ busy: 'Making the label', problem: null })
        try {
          await dev.makeLabel(priorityLabel(word))
          change({ labels: [...get().labels, priorityLabel(word)], said: `Made the label “${priorityLabel(word)}”.` })
        } catch (error) {
          change({ problem: words(error) })
        } finally {
          change({ busy: null })
        }
      })()
    },
    toggleOpen: () => {
      const detail = get().detail
      if (detail && 'value' in detail) void act(detail.value.row.open ? 'Closing' : 'Reopening', number => repo.setIssueOpen(number, !detail.value.row.open))
    },
    comment: (text: string) => {
      const number = get().picked
      if (number === null || !text.trim()) return Promise.resolve(false)
      return repo.comment(number, text.trim()).then(() => (void readDetail(number), true), error => (change({ problem: words(error) }), false))
    },

    // Start work.
    makeBranch() {
      const name = branchName()
      const dev = holder.dev
      if (!name || !dev) return
      void act('Making the branch', () => dev.startBranch(name))
    },
    copyBranch() {
      const name = branchName()
      if (name) void copyText(name).then(() => change({ said: `Copied ${name}.` }))
    },
    /** The message that starts work on the picked issue, or plans it. */
    startMessage(plan: boolean): Promise<Message | null> {
      const detail = get().detail
      if (!detail || !('value' in detail)) return Promise.resolve(null)
      const { row, body, url } = detail.value
      return compose({ kind: 'issue', number: row.number, title: row.title, body, labels: row.labels.map(label => label.name), url, plan }).then(message => message && { ...message, plan })
    },
    linearMessage: (issue: LinearAssigned['issues'][number], plan: boolean) => compose({ kind: 'linear', identifier: issue.identifier, title: issue.title, url: issue.url, state: issue.state, priority: issue.priority, plan }).then(message => message && { ...message, plan }),

    // A new issue.
    openDraft() {
      change({ drafting: { busy: false, problem: null } })
      void readChoices()
    },
    /** Closing the box keeps what was written. */
    closeDraft: () => change({ drafting: null }),
    typeDraft: (next: Partial<Draft>) => keepDraft({ ...get().draft, ...next }),
    toggleDraft(field: 'labels' | 'assignees', name: string) {
      const have = get().draft[field]
      keepDraft({ ...get().draft, [field]: have.includes(name) ? have.filter(other => other !== name) : [...have, name] })
    },
    async createDraft() {
      const { draft, drafting } = get()
      if (!holder.dev || !drafting || drafting.busy) return
      change({ drafting: { busy: true, problem: null } })
      try {
        const number = await holder.dev.createIssueWith(draft)
        keepDraft(EMPTY)
        change({ drafting: null, said: `Made issue #${number}.` })
        await readList()
        pick(number)
      } catch (error) {
        change({ drafting: { busy: false, problem: words(error) } })
      }
    },

    // Several at once.
    setSelecting: (selecting: boolean) => change({ selecting, chosen: [] }),
    tick(number: number) {
      const { chosen } = get()
      change({ chosen: chosen.includes(number) ? chosen.filter(other => other !== number) : [...chosen, number] })
    },
    tickAll: (numbers: number[]) => change({ chosen: numbers }),
    askBulk(kind: 'close' | 'label' | 'assign') {
      if (get().chosen.length === 0) return
      change({ bulk: { kind, value: '', busy: false, problem: null, done: 0 } })
      void readChoices()
    },
    chooseBulk(value: string) {
      const bulk = get().bulk
      if (bulk) change({ bulk: { ...bulk, value } })
    },
    cancelBulk: () => change({ bulk: null }),
    /** Does the move to each picked issue, one after another, and says how many it reached. Only from the box that counts them. */
    async runBulk() {
      const { bulk, chosen } = get()
      if (!bulk || bulk.busy || !holder.dev || chosen.length === 0) return
      if (bulk.kind !== 'close' && !bulk.value) return void change({ bulk: { ...bulk, problem: 'Choose one first.' } })
      change({ bulk: { ...bulk, busy: true, problem: null, done: 0 } })
      const failed: string[] = []
      let done = 0
      for (const number of chosen) {
        try {
          const row = rowOf(number)
          if (bulk.kind === 'close') await repo.setIssueOpen(number, false)
          else if (bulk.kind === 'label') await holder.dev.editIssue(number, { labels: [...new Set([...(row?.labels.map(label => label.name) ?? []), bulk.value])] })
          else await holder.dev.editIssue(number, { assignees: [...new Set([...(row?.assignees ?? []), bulk.value])] })
          done++
          change({ bulk: { ...bulk, busy: true, problem: null, done } })
        } catch (error) {
          failed.push(`#${number}: ${words(error)}`)
        }
      }
      change({ bulk: failed.length > 0 ? { ...bulk, busy: false, done, problem: `${done} of ${chosen.length} done. ${failed.join(' ')}` } : null, chosen: failed.length > 0 ? get().chosen : [], said: failed.length > 0 ? null : `${bulk.kind === 'close' ? 'Closed' : bulk.kind === 'label' ? 'Labelled' : 'Assigned'} ${done} ${done === 1 ? 'issue' : 'issues'}.` })
      await readList()
    },
  }
}

export type IssuesStore = ReturnType<typeof createIssuesStore>
