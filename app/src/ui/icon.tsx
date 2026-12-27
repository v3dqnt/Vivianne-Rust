// The app's icons (Iconoir 7.12.2, and the Lucide ones the old app took from its kit; `icons/README.md`), tinted
// with a theme colour.
import back from './icons/arrow-left.svg' with { type: 'text' }
import chart from './icons/chart-column.svg' with { type: 'text' }
import chevronDown from './icons/chevron-down.svg' with { type: 'text' }
import close from './icons/close.svg' with { type: 'text' }
import inbox from './icons/inbox.svg' with { type: 'text' }
import issues from './icons/circle-dot.svg' with { type: 'text' }
import pair from './icons/users.svg' with { type: 'text' }
import plus from './icons/plus.svg' with { type: 'text' }
import reviews from './icons/git-pull-request.svg' with { type: 'text' }
import search from './icons/search.svg' with { type: 'text' }
import settings from './icons/settings.svg' with { type: 'text' }
import changes from './icons/clock.svg' with { type: 'text' }
import explore from './icons/globe.svg' with { type: 'text' }
import git from './icons/github.svg' with { type: 'text' }
import branch from './icons/git-branch.svg' with { type: 'text' }
import tag from './icons/tag.svg' with { type: 'text' }
import home from './icons/folder.svg' with { type: 'text' }
import panel from './icons/panel-right.svg' with { type: 'text' }
import panelLeft from './icons/panel-left.svg' with { type: 'text' }
import cloud from './icons/cloud.svg' with { type: 'text' }
import monitor from './icons/monitor.svg' with { type: 'text' }
import phone from './icons/smartphone.svg' with { type: 'text' }
import terminal from './icons/square-terminal.svg' with { type: 'text' }
import more from './icons/ellipsis.svg' with { type: 'text' }
import newChat from './icons/square-pen.svg' with { type: 'text' }
import copy from './icons/copy.svg' with { type: 'text' }
import eye from './icons/eye.svg' with { type: 'text' }
import info from './icons/info.svg' with { type: 'text' }
import file from './icons/file-text.svg' with { type: 'text' }
import chevronRight from './icons/chevron-right.svg' with { type: 'text' }
import quote from './icons/undo-2.svg' with { type: 'text' }
import rewind from './icons/undo.svg' with { type: 'text' }
import bot from './icons/bot.svg' with { type: 'text' }
import dashboard from './icons/layout-dashboard.svg' with { type: 'text' }
import page from './icons/file.svg' with { type: 'text' }
import apps from './icons/layout-grid.svg' with { type: 'text' }
import folderOpen from './icons/folder-open.svg' with { type: 'text' }
import network from './icons/network.svg' with { type: 'text' }
import refresh from './icons/refresh-cw.svg' with { type: 'text' }
import replace from './icons/replace.svg' with { type: 'text' }
import warning from './icons/triangle-alert.svg' with { type: 'text' }
import ok from './icons/circle-check.svg' with { type: 'text' }
import failed from './icons/circle-x.svg' with { type: 'text' }
import mic from './icons/mic.svg' with { type: 'text' }
import audioLines from './icons/audio-lines.svg' with { type: 'text' }
import check from './icons/check.svg' with { type: 'text' }
import user from './icons/user.svg' with { type: 'text' }
import palette from './icons/palette.svg' with { type: 'text' }
import frame from './icons/frame.svg' with { type: 'text' }
import heart from './icons/heart.svg' with { type: 'text' }
import bookOpen from './icons/book-open.svg' with { type: 'text' }
import star from './icons/star.svg' with { type: 'text' }
import calendar from './icons/calendar.svg' with { type: 'text' }
import asterisk from './icons/asterisk.svg' with { type: 'text' }
import bell from './icons/bell.svg' with { type: 'text' }
import pencil from './icons/pencil.svg' with { type: 'text' }
import knob from './icons/knob.svg' with { type: 'text' }
import arrowUp from './icons/arrow-up.svg' with { type: 'text' }
import square from './icons/square.svg' with { type: 'text' }
import stop from './icons/stop.svg' with { type: 'text' }
import minus from './icons/minus.svg' with { type: 'text' }
import link from './icons/link.svg' with { type: 'text' }
import trophy from './icons/trophy.svg' with { type: 'text' }
import chatBubble from './icons/chat-bubble.svg' with { type: 'text' }
import rocket from './icons/rocket.svg' with { type: 'text' }
import share from './icons/share-android.svg' with { type: 'text' }
import medal from './icons/medal.svg' with { type: 'text' }
import github from './icons/brand-github.svg' with { type: 'text' }
import leetcode from './icons/brand-leetcode.svg' with { type: 'text' }
import kaggle from './icons/brand-kaggle.svg' with { type: 'text' }
import list from './icons/list.svg' with { type: 'text' }
import columns from './icons/columns.svg' with { type: 'text' }

const ICONS = { cloud, monitor, phone, branch, tag, list, columns, refresh, minus, link, trophy, chatBubble, rocket, share, medal, github, leetcode, kaggle, knob, user, palette, frame, heart, bookOpen, star, calendar, asterisk, bell, pencil, check, mic, audioLines, arrowUp, square, stop, failed, bot, dashboard, apps, page, folderOpen, network, replace, warning, ok, chevronRight, file, copy, eye, info, quote, rewind, back, more, newChat, panelLeft, terminal, chart, chevronDown, changes, close, explore, git, home, inbox, issues, pair, panel, plus, reviews, search, settings }

export type IconName = keyof typeof ICONS

/** The icon a name (from a micro-app's manifest, say) stands for, or nothing when the set has no such icon. */
export const iconNamed = (name?: string | null): IconName | null => (name && Object.hasOwn(ICONS, name) ? (name as IconName) : null)

export function Icon({ name, color, size = 15 }: { name: IconName; color: string; size?: number }) {
  return <svg source={ICONS[name].replaceAll('currentColor', '#000')} style={{ width: size, height: size, flexShrink: 0, color }} />
}
