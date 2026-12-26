// The pages the window can show.

export type Page =
  /** `link` is an invitation the Multiplayer page opens with. `pull` is the pull request Reviews opens at, `project` the shared project Explore opens at, `tab` Home's tab. */
  | { name: 'home' | 'inbox' | 'issues' | 'reviews' | 'changes' | 'git' | 'pair' | 'explore' | 'usage' | 'apps' | 'superbot'; pull?: number; /** The issue Issues opens at. */ issue?: number; project?: string; link?: string; tab?: 'discover' | 'library' | 'machines'; /** Git's own tab; the others of its tabs are pages by name. */ git?: 'history' | 'overview' | 'actions' | 'releases' }
  /** A thread, or its trace. */
  | { name: 'thread' | 'trace'; id: string }

/** The pages the sidebar lists, in its order. Home is reached from Explore at the sidebar's foot or its search.
 * Explore is Home's Discover tab, opened at a shared project from the project's menu. */
export const LISTED = [
  { name: 'inbox', title: 'Inbox' },
  { name: 'git', title: 'Git' },
  { name: 'apps', title: 'Apps' },
  { name: 'pair', title: 'Multiplayer' },
] as const

/** The Git tab's own tabs, in their order. */
export const GIT_TABS = [
  { id: 'history', label: 'History' },
  { id: 'changes', label: 'Changes' },
  { id: 'reviews', label: 'Reviews' },
  { id: 'issues', label: 'Issues' },
  { id: 'overview', label: 'Overview' },
  { id: 'actions', label: 'Actions' },
  { id: 'releases', label: 'Releases' },
] as const

export type GitTab = (typeof GIT_TABS)[number]['id']

/** Which of Git's tabs a page is, if it is one. */
export function gitTab(page: Page): GitTab | undefined {
  if (page.name === 'git') return page.git ?? 'history'
  return page.name === 'changes' || page.name === 'reviews' || page.name === 'issues' ? page.name : undefined
}

export const gitPage = (tab: GitTab): Page => (tab === 'changes' || tab === 'reviews' || tab === 'issues' ? { name: tab } : { name: 'git', git: tab })

/** The name the sidebar lists a page under. */
export const listedAs = (page: Page) => (gitTab(page) ? 'git' : page.name)

/** The pages that are a list beside what is picked from it. Both start at the top of the window, level with the sidebar,
 * and the window's buttons lie over the second's corner. */
export const beside = (page: Page) => gitTab(page) !== undefined

/** What the strip over the page calls it. Home, a thread, Git and Shared projects name themselves, and so do Pair, Usage
 * and the pages that are a list beside what is picked. */
export function namedAbove(page: Page): string | undefined {
  return ['inbox', 'apps', 'trace'].includes(page.name) ? titleOf(page) : undefined
}

const TITLES: Record<string, string> = { home: 'Home', issues: 'Issues', reviews: 'Reviews', changes: 'Changes', explore: 'Home', superbot: 'Superbot', usage: 'Usage', trace: 'Trace' }

export function titleOf(page: Page): string {
  return LISTED.find(listed => listed.name === page.name)?.title ?? TITLES[page.name] ?? 'Thread'
}
