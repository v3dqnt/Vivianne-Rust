// The pages the window can show.

export type Page =
  /** `link` is an invitation the Multiplayer page opens with. `pull` is the pull request Reviews opens at, `project` the shared project Explore opens at, `tab` Home's tab. */
  | { name: 'home' | 'inbox' | 'issues' | 'reviews' | 'changes' | 'git' | 'pair' | 'explore' | 'usage'; pull?: number; project?: string; link?: string; tab?: 'discover' | 'library' | 'machines' }
  /** A thread, or its trace. */
  | { name: 'thread' | 'trace'; id: string }

/** The pages the sidebar lists, in its order. Home is reached from Explore at the sidebar's foot or its search, Git
 * from a chat. Explore is Home's Discover tab, opened at a shared project from the project's menu. */
export const LISTED = [
  { name: 'inbox', title: 'Inbox' },
  { name: 'issues', title: 'Issues' },
  { name: 'reviews', title: 'Reviews' },
  { name: 'changes', title: 'Changes' },
  { name: 'pair', title: 'Multiplayer' },
] as const

/** What the strip over the page calls it. Home, a thread, Git and Shared projects name themselves, and so do Pair and
 * Usage. */
export function namedAbove(page: Page): string | undefined {
  return ['inbox', 'issues', 'reviews', 'changes', 'trace'].includes(page.name) ? titleOf(page) : undefined
}

const TITLES: Record<string, string> = { home: 'Home', git: 'Git', explore: 'Home', usage: 'Usage', trace: 'Trace' }

export function titleOf(page: Page): string {
  return LISTED.find(listed => listed.name === page.name)?.title ?? TITLES[page.name] ?? 'Thread'
}
