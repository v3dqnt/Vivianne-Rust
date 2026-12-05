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
import home from './icons/folder.svg' with { type: 'text' }
import panel from './icons/panel-right.svg' with { type: 'text' }
import panelLeft from './icons/panel-left.svg' with { type: 'text' }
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
import folderOpen from './icons/folder-open.svg' with { type: 'text' }
import network from './icons/network.svg' with { type: 'text' }
import replace from './icons/replace.svg' with { type: 'text' }
import warning from './icons/triangle-alert.svg' with { type: 'text' }
import ok from './icons/circle-check.svg' with { type: 'text' }
import failed from './icons/circle-x.svg' with { type: 'text' }
import mic from './icons/mic.svg' with { type: 'text' }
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

const ICONS = { knob, user, palette, frame, heart, bookOpen, star, calendar, asterisk, bell, pencil, check, mic, arrowUp, square, failed, bot, dashboard, page, folderOpen, network, replace, warning, ok, chevronRight, file, copy, eye, info, quote, rewind, back, more, newChat, panelLeft, terminal, chart, chevronDown, changes, close, explore, git, home, inbox, issues, pair, panel, plus, reviews, search, settings }

export type IconName = keyof typeof ICONS

export function Icon({ name, color, size = 15 }: { name: IconName; color: string; size?: number }) {
  return <svg source={ICONS[name].replaceAll('currentColor', '#000')} style={{ width: size, height: size, flexShrink: 0, color }} />
}
