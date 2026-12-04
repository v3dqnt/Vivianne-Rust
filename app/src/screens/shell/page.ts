// The pages the window can show.

export type Page =
  /** `pull` is the pull request Reviews opens at. */
  | { name: 'home' | 'inbox' | 'issues' | 'reviews' | 'changes' | 'git' | 'pair' | 'explore' | 'usage' | 'settings'; pull?: number }
  | { name: 'thread'; id: string }

/** The pages the sidebar lists, in its order. */
export const LISTED = [
  { name: 'home', title: 'Home' },
  { name: 'inbox', title: 'Inbox' },
  { name: 'issues', title: 'Issues' },
  { name: 'reviews', title: 'Reviews' },
  { name: 'changes', title: 'Changes' },
  { name: 'git', title: 'Git' },
  { name: 'pair', title: 'Pair' },
  { name: 'explore', title: 'Shared projects' },
] as const

const TITLES: Record<string, string> = { usage: 'Usage', settings: 'Settings' }

export function titleOf(page: Page): string {
  return LISTED.find(listed => listed.name === page.name)?.title ?? TITLES[page.name] ?? 'Thread'
}
