// The side panels and source control.
import type { DevServer, FrameSummary, LogLine, TraceAsk, TraceDetail, TracePage, FileStanding, HistoryFile, HistoryPick, HistoryView, KeyPress, OpenApp, OpenedFile, TerminalRun, TerminalUpdate, TreeRow } from './types/panels'
import type { ActionRun, Handover, IssueDetail, IssuesPage, LinearAssigned, Listing, MergeMessage, PullDetail, PullDraft, PullsPage, Release, RepositoryOverview, ReviewPane, RunDetail, RunMove, SyncMove } from './types/repository'
import { native } from './native'

/** Opens an https page in the default browser. Anything else is refused. */
export const openAddress = (address: string): void => native.openAddress(address)
export const copyText = async (text: string): Promise<void> => void (await native.copyText(text))

/** What micro-apps show in their panels. */
export type AppCard = { id: string; title: string; actions: string[] }
export type AppColumn = { title: string; cards: AppCard[] }
export type AppPanel = { app: string; title: string; text: string; columns: AppColumn[] | null }
export type AppInfo = {
  id: string
  name: string
  version: string
  status: 'pending' | 'approved' | 'disabled'
  icon: string | null
  requested: string[]
  granted: string[]
  folders: string[]
  dailyTokens: number
  spentToday: number
}
/** Every micro-app the person has met. */
export const appList = async (): Promise<AppInfo[]> =>
  (JSON.parse(await native.appList()) as Record<string, unknown>[]).map(a => ({
    id: a.id as string,
    name: a.name as string,
    version: a.version as string,
    status: a.status as AppInfo['status'],
    icon: (a.icon as string | null) ?? null,
    requested: a.requested as string[],
    granted: a.granted as string[],
    folders: a.folders as string[],
    dailyTokens: a.daily_tokens as number,
    spentToday: a.spent_today as number,
  }))
export const appPanels = async (): Promise<AppPanel[]> => JSON.parse(await native.appPanels())
/** The person pressed a button on a card; the app collects it. */
export const pressAppCard = async (app: string, card: string, action: string): Promise<void> => void (await native.appPanelPress(app, card, action))

export const files = {
  tree: async (root: string, expanded: string[] = []): Promise<TreeRow[]> => JSON.parse(await native.fileTree(root, expanded)),
  open: async (path: string): Promise<OpenedFile> => JSON.parse(await native.openFile(path)),
  standing: async (path: string): Promise<FileStanding> => JSON.parse(await native.fileState(path)),
  apps: async (): Promise<OpenApp[]> => JSON.parse(await native.openApps()),
  openIn: (path: string, app: string) => native.openInApp(path, app),
}

// The Changes page of one folder. Call `refresh` on a timer while it shows, and draw `view` when it says true.
export const history = (root: string) => {
  const page = new native.NativeHistory(root)
  return {
    refresh: async (): Promise<boolean> => JSON.parse(await page.refresh()),
    view: (): HistoryView => JSON.parse(page.view()),
    commitFiles: async (hash: string): Promise<HistoryFile[]> => JSON.parse(await page.commitFiles(hash)),
    diff: async (pick: HistoryPick): Promise<string> => JSON.parse(await page.diff(JSON.stringify(pick))),
    discardQuestion: (paths: string[]): { title: string; detail: string; paths: string[] } =>
      JSON.parse(page.discardQuestion(paths)),
    move: async (kind: 'stage' | 'unstage' | 'discard', paths: string[]) => void (await page.workMove(kind, paths)),
    commit: async (message: string) => void (await page.commit(message)),
  }
}

// A folder's repository: the Git, Reviews and Issues pages. Everything but the local overview and the watched
// repositories asks GitHub with the saved token.
export const repository = (root: string) => {
  const repo = new native.NativeRepository(root)
  const asked = async <T>(answer: Promise<string>): Promise<T> => JSON.parse(await answer)
  const done = async (answer: Promise<string>) => void (await answer)
  return {
    overview: (askGithub = false) => asked<RepositoryOverview | null>(repo.overview(askGithub)),
    sync: (wanted: SyncMove) => asked<string>(repo.sync(wanted)),
    checkOut: (branch: string, pr: number | null = null) => asked<string>(repo.checkOut(branch, pr)),
    openPull: (draft: PullDraft) => asked<string>(repo.openPull(JSON.stringify(draft))),
    pulls: (closed = false) => asked<PullsPage>(repo.pulls(closed)),
    pull: (id: number) => asked<PullDetail>(repo.pull(id)),
    setPullOpen: (id: number, open: boolean) => done(repo.setPullOpen(id, open)),
    comment: (id: number, text: string) => done(repo.comment(id, text)),
    prepareMerge: (id: number) => asked<MergeMessage>(repo.prepareMerge(id)),
    merge: (id: number, headline: string, body: string, auto: boolean) => asked<string>(repo.merge(id, headline, body, auto)),
    issues: (closed = false) => asked<IssuesPage>(repo.issues(closed)),
    issue: (id: number) => asked<IssueDetail>(repo.issue(id)),
    createIssue: (title: string) => asked<number>(repo.createIssue(title)),
    setIssueOpen: (id: number, open: boolean) => done(repo.setIssueOpen(id, open)),
    watched: (): string[] => JSON.parse(repo.watched()),
    watch: (typed: string): string => repo.watch(typed),
    unwatch: (name: string) => repo.unwatch(name),
    runs: (target: string | null = null) => asked<Listing<ActionRun>>(repo.runs(target)),
    run: (target: string | null, id: number) => asked<RunDetail>(repo.run(target, id)),
    jobLog: (target: string | null, job: number) => asked<{ text: string; lines: number; cut: boolean }>(repo.jobLog(target, job)),
    changeRun: (target: string | null, id: number, wanted: RunMove) => done(repo.changeRun(target, id, wanted)),
    releases: () => asked<Listing<Release>>(repo.releases()),
    reviewPane: (id: number, head: string) => asked<ReviewPane>(repo.reviewPane(id, head)),
    startReview: (id: number) => done(repo.startReview(id)),
    stopReview: (id: number) => done(repo.stopReview(id)),
    sendFindings: (id: number, chosen: number[]) => asked<Handover>(repo.sendFindings(id, chosen)),
    explain: (id: number) => asked<string>(repo.explain(id)),
  }
}

export const linearIssues = {
  connected: async (): Promise<boolean> => JSON.parse(await native.linearConnected()),
  assigned: async (): Promise<LinearAssigned> => JSON.parse(await native.linearAssigned()),
}

// The Trace page of one saved conversation. Call `refresh` on a timer while it shows.
export const trace = (thread: string) => {
  const page = native.openTrace(thread)
  return {
    refresh: async (running: boolean): Promise<boolean> => JSON.parse(await page.refresh(running)),
    view: (ask: TraceAsk): TracePage => JSON.parse(page.view(JSON.stringify(ask))),
    detail: (index: number): TraceDetail | null => JSON.parse(page.detail(index)),
  }
}

export const performanceLog = {
  summarise: (intervals: number[]): FrameSummary | null => JSON.parse(native.summariseFrames(intervals)),
  lines: (): LogLine[] => JSON.parse(native.appLog()),
  clear: () => native.clearAppLog(),
}

export const devServer = {
  state: (folder: string): DevServer | null => JSON.parse(native.devServerState(folder)),
  toggle: (folder: string) => native.toggleDevServer(folder),
}

// A shell in a folder. Draw `lines` again after each update; `close` ends the shell.
export const terminal = (
  dir: string,
  columns: number,
  lines: number,
  onUpdates: (batch: TerminalUpdate[]) => void,
  command: string | null = null,
) => {
  const shell = native.openTerminal(dir, columns, lines, command, json => onUpdates(JSON.parse(json)))
  return {
    press: (key: KeyPress): boolean => shell.press(JSON.stringify(key)),
    resize: (columns: number, lines: number) => shell.resize(columns, lines),
    scroll: (lines: number) => shell.scroll(lines),
    lines: (): TerminalRun[][] => JSON.parse(shell.lines()),
    ended: (): boolean => shell.ended(),
    close: () => shell.close(),
  }
}

export const suggestMessage = async (root: string, pr = false, base = '', branch = ''): Promise<{ title: string; body: string }> =>
  JSON.parse(await native.suggestMessage(root, pr, base, branch))
