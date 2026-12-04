// The pages the window can show.

export type Page =
  /** `pull` is the pull request Reviews opens at, `project` the shared project Explore opens at. */
  | { name: 'home' | 'inbox' | 'issues' | 'reviews' | 'changes' | 'git' | 'pair' | 'explore' | 'usage' | 'settings'; pull?: number; project?: string }
  /** A thread, or its trace. */
  | { name: 'thread' | 'trace'; id: string }

/** The pages the sidebar lists, in its order. Home is reached by search, Git from a chat, and shared projects from
 * the project's menu. */
export const LISTED = [
  { name: 'inbox', title: 'Inbox' },
  { name: 'issues', title: 'Issues' },
  { name: 'reviews', title: 'Reviews' },
  { name: 'changes', title: 'Changes' },
  { name: 'pair', title: 'Pair' },
] as const

/** What the strip over the page calls it. Home, a thread, Git and Shared projects name themselves, and so do Pair and
 * Usage. */
export function namedAbove(page: Page): string | undefined {
  return ['inbox', 'issues', 'reviews', 'changes', 'trace'].includes(page.name) ? titleOf(page) : undefined
}

const TITLES: Record<string, string> = { home: 'Home', git: 'Git', explore: 'Shared projects', usage: 'Usage', settings: 'Settings', trace: 'Trace' }

export function titleOf(page: Page): string {
  return LISTED.find(listed => listed.name === page.name)?.title ?? TITLES[page.name] ?? 'Thread'
}
