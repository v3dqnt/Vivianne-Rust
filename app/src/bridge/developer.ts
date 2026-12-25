// What the Changes, Reviews and Issues pages ask beyond a repository's own reads, and what they keep between launches.
import type { IssueRow } from './types/repository'
import type { Ask, Inspect, IssueEdit, Message, NewIssue, Submission, WorkingPane } from './types/developer'
import { native } from './native'

export const developer = (root: string) => {
  const dev = new native.NativeDeveloper(root)
  const asked = async <T>(answer: Promise<string>): Promise<T> => JSON.parse(await answer)
  const done = async (answer: Promise<string>) => void (await answer)
  return {
    workingPane: () => asked<WorkingPane>(dev.workingPane()),
    /** Starts a review of these files (all when none). `thread` is the one it is charged to. */
    workingReview: (files: string[], thread: string | null) => done(dev.workingReview(JSON.stringify(files), thread ?? '')),
    workingStop: () => done(dev.workingStop()),
    inspect: () => asked<Inspect>(dev.inspect()),
    handover: (ask: Ask) => asked<Message>(dev.handover(JSON.stringify(ask))),
    submitReview: (id: number, review: Submission) => asked<string>(dev.submitReview(id, JSON.stringify(review))),
    createIssueWith: (issue: NewIssue) => asked<number>(dev.createIssueWith(JSON.stringify(issue))),
    editIssue: (id: number, edit: IssueEdit) => done(dev.editIssue(id, JSON.stringify(edit))),
    labels: () => asked<IssueRow['labels']>(dev.labels()),
    assignable: () => asked<string[]>(dev.assignable()),
    makeLabel: (name: string) => done(dev.makeLabel(name)),
    branchName: (id: number, title: string): string => dev.branchName(id, title),
    startBranch: (name: string) => asked<string>(dev.startBranch(name)),
  }
}

/** How long a change waits before it is written, so typing in a draft is one write, not one per key. */
const WRITE_AFTER = 300

const held = new Map<string, unknown>()
const writing = new Map<string, ReturnType<typeof setTimeout>>()

/** What the pages keep under `~/.viv`: capped, and never in the repository. Read once from the file and then from memory;
 * written a moment after the last change, off the drawing thread. */
export const pageMemory = {
  get: <T>(scope: string): T | null => {
    if (held.has(scope)) return held.get(scope) as T | null
    try {
      const value = JSON.parse(native.keptGet(scope)) as T | null
      held.set(scope, value)
      return value
    } catch {
      return null
    }
  },
  put: (scope: string, value: unknown): void => {
    held.set(scope, value ?? null)
    clearTimeout(writing.get(scope))
    writing.set(
      scope,
      setTimeout(() => {
        writing.delete(scope)
        // A page that cannot keep its state still works.
        void native.keptPut(scope, JSON.stringify(held.get(scope) ?? null)).catch(() => {})
      }, WRITE_AFTER),
    )
  },
}

/** Whether diffs are shown side by side: one choice for every page, kept with the app's other diff choices. */
export const diffSplit = {
  get: (): boolean => native.diffSideBySide(),
  set: (on: boolean) => native.setDiffSideBySide(on),
}
