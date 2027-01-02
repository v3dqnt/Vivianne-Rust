// The icon each page is listed by, in the sidebar and in the rail it folds to.
import type { IconName } from '../../ui/icon'
import type { LISTED } from './page'

export const PAGE_ICONS: Record<(typeof LISTED)[number]['name'], IconName> = {
  inbox: 'inbox',
  issues: 'issues',
  reviews: 'reviews',
  changes: 'changes',
  pair: 'pair',
}
