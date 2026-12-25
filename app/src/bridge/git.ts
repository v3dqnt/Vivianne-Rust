// The Git client of one folder.
import type { GitDetails, GitExtent, GitListed, GitPatch, GitPatchAsk, GitRef, GitRow, GitScope } from './types/git'
import { native } from './native'

/** `rows`, `place` and `listed` answer at once, from what was read. The rest run git and are waited for. */
export const gitHistory = (root: string) => {
  const git = new native.NativeGit(root)
  return {
    open: async (scope: GitScope): Promise<GitExtent> => JSON.parse(await git.open(JSON.stringify(scope))),
    more: async (): Promise<GitExtent> => JSON.parse(await git.more()),
    refresh: async (): Promise<GitExtent> => JSON.parse(await git.refresh()),
    search: async (typed: string): Promise<GitExtent> => JSON.parse(await git.search(typed)),
    rows: (from: number, count: number): GitRow[] => JSON.parse(git.rows(from, count)),
    /** Where a commit is among the rows shown. */
    place: (oid: string): number | null => JSON.parse(git.place(oid)),
    listed: (): GitListed[] => JSON.parse(git.listed()),
    details: async (oid: string, against = 0): Promise<GitDetails> => JSON.parse(await git.details(oid, against)),
    containing: async (oid: string): Promise<GitRef[]> => JSON.parse(await git.containing(oid)),
    patch: async (ask: GitPatchAsk): Promise<GitPatch> => JSON.parse(await git.patch(JSON.stringify(ask))),
  }
}

export type GitHistory = ReturnType<typeof gitHistory>
