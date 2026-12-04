// The app's icons (Iconoir 7.12.2, MIT; `icons/LICENSE`), tinted with a theme colour.
import chart from './icons/file-chart-pie.svg' with { type: 'text' }
import chevronDown from './icons/chevron-down.svg' with { type: 'text' }
import close from './icons/close.svg' with { type: 'text' }
import inbox from './icons/inbox.svg' with { type: 'text' }
import issues from './icons/info.svg' with { type: 'text' }
import pair from './icons/user.svg' with { type: 'text' }
import plus from './icons/plus.svg' with { type: 'text' }
import reviews from './icons/folder-git-2.svg' with { type: 'text' }
import search from './icons/search.svg' with { type: 'text' }
import settings from './icons/settings.svg' with { type: 'text' }
import changes from './icons/undo-2.svg' with { type: 'text' }
import explore from './icons/globe.svg' with { type: 'text' }
import git from './icons/github.svg' with { type: 'text' }
import home from './icons/folder.svg' with { type: 'text' }
import panel from './icons/panel-right.svg' with { type: 'text' }

const ICONS = { chart, chevronDown, changes, close, explore, git, home, inbox, issues, pair, panel, plus, reviews, search, settings }

export type IconName = keyof typeof ICONS

export function Icon({ name, color, size = 15 }: { name: IconName; color: string; size?: number }) {
  return <svg source={ICONS[name].replaceAll('currentColor', '#000')} style={{ width: size, height: size, flexShrink: 0, color }} />
}
