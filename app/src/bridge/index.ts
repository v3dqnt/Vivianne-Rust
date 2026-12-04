// The one place the interface meets the Rust add-on: loading it, and JSON in and out.
import type { AppUpdate, ExportTarget, Sidebar, ThreadRow } from './types/app'
import type { Machine } from './types/machines'
import type { Appearance, FileAccess, LayoutPage, Reliability } from './types/settings'
import type { ConnectionApp, McpServer } from './types/connections'
import type { Picture, PictureKind, Profile, Recorded, Sharing } from './types/diagnostics'
import type { BackgroundWork, DevServer, FrameSummary, LogLine, TraceAsk, TraceDetail, TracePage, FileStanding, HistoryFile, HistoryPick, HistoryView, KeyPress, OpenApp, OpenedFile, TerminalRun, TerminalUpdate, TreeRow } from './types/panels'
import type { ActionRun, Handover, IssueDetail, IssueRow, LinearAssigned, Listing, MergeMessage, PullDetail, PullDraft, PullRow, Release, RepositoryOverview, ReviewPane, RunDetail, RunMove, SyncMove } from './types/repository'
import type { SavedMachine } from './types/savedMachines'
import type { UsageAsk, UsagePage } from './types/usage'
import type { ExploreCommand, ExplorePage, ProjectAction, ProjectQuestion } from './types/explore'
import type { Pairing } from './types/pairing'
import type { ModelPick, SourceControlPage, SourceControlSwitch, SourceControlTools } from './types/sourceControl'
import type { BrowserPage, ComputerPage, FoundRelease } from './types/operate'
import type { AutomationRow, TaskChoices, TaskForm, TaskList, TaskState } from './types/automations'
import type { AgentAuth, AgentReport, CodingAgent, CustomProvider, KeyPool, ProviderForm, Providers, Routing } from './types/providers'
import type { Engine, Hindsight, MemoryFacts, MemoryHit, MemoryPage } from './types/memory'
import type { Asked, ChatUpdate, Controls, Item, Mode, ModelChoice, Sent, Step, Suggestion, Thinking } from './types/chat'

export type * from './types/app'
export type * from './types/automations'
export type * from './types/chat'
export type * from './types/connections'
export type * from './types/diagnostics'
export type * from './types/machines'
export type * from './types/operate'
export type * from './types/memory'
export type * from './types/panels'
export type * from './types/providers'
export type * from './types/repository'
export type * from './types/savedMachines'
export type * from './types/settings'
export type * from './types/sourceControl'
export type * from './types/usage'
export type * from './types/explore'
export type * from './types/pairing'

interface NativeChat {
  send(json: string): void
  cancel(): void
  answer(id: string, allow: boolean): boolean
  items(): string
  work(): string
  jobOutput(id: string): string
  stopJob(id: string): void
  stopSubagent(id: string): void
  open(thread: string): void
  controls(): string
  setMode(mode: string): void
  setSandbox(mode: string): void
  setTeam(on: boolean): void
  teamOffNeedsOk(): boolean
  planReady(): boolean
  leavePlan(): void
  approvePlan(thinking: string): void
  lookUpModels(): void
  models(): string
  selectModel(provider: string, id: string): void
  suggest(text: string, cursor: number): Promise<string>
  command(name: string): string
  runAutomation(name: string, prompt: string, steps: string, thinking: string): void
  runScheduled(name: string, message: string, isNew: boolean, thinking: string): void
  offerResume(): void
  undoLastRun(): void
  rewind(index: number): void
  messageText(index: number): string | null
  refreshFigures(): void
  setFocused(focused: boolean): void
}

interface NativeApp {
  start(): void
  workspace(): string
  newThread(): string
  openSaved(id: string): string
  thread(id: string): NativeChat | null
  listen(id: string, onUpdates: (json: string) => void): boolean
  close(id: string): boolean
  browse(folder: string): void
  switchProject(folder: string, leaving?: string): string
  goTo(id: string): void
  handOver(id: string, text: string): Promise<string>
  offerResumable(): string
  sidebar(): Promise<string>
  threadRows(): Promise<string>
  setBanner(picture: string | null): void
  exportTarget(id: string, zip: boolean): string
  export(id: string, path: string, zip: boolean): Promise<string>
}

const native = require('../../native/vivianne.node') as {
  start(helperPath: string): void
  shutdown(): void
  openChat(workspace: string, onUpdates: (json: string) => void): NativeChat
  openApp(workspace: string, onUpdates: (json: string) => void): NativeApp
  reliabilityPage(): string
  setAutoRetry(on: boolean): Promise<string>
  addFallback(text: string): Promise<string>
  removeFallback(index: number): Promise<string>
  setLimit(key: string, value: number): Promise<string>
  fileAccessPage(): string
  setDefaultSandbox(mode: string): Promise<string>
  appearancePage(): string
  setAppearance(look: string): void
  layoutPage(): string
  setSidebarSide(side: string): void
  setShortcut(id: string, keys: string): void
  resetShortcut(id: string): void
  memoryFacts(root: string): Promise<string>
  setMemorySwitch(root: string, which: string, on: boolean): Promise<string>
  saveMemoryPages(root: string, pages: string): Promise<string>
  searchMemory(root: string, query: string): Promise<string>
  tidyMemory(root: string): Promise<string>
  eraseMemory(root: string): Promise<string>
  hindsightPage(): Promise<string>
  saveHindsight(settings: string, key: string): Promise<string>
  testHindsight(settings: string): Promise<string>
  enginePage(): string
  saveEngine(prefer: string, provider: string, model: string): Promise<string>
  testEngine(): Promise<string>
  automationsPage(): string
  setAutomation(id: string, on: boolean): void
  deleteAutomation(id: string): void
  tasksPage(state: string | undefined, query: string): string
  taskChoices(): string
  openTask(id?: string): string
  taskSavable(form: string): boolean
  saveTask(form: string): string
  reviewTask(form: string): string
  setTaskActive(id: string, active: boolean, seen: number): void
  runTask(id: string): void
  deleteTask(id: string): void
  clearEndedTasks(): number
  browserPage(): string
  setBrowser(on: boolean): Promise<string>
  setBrowserAuto(on: boolean): void
  setBrowserHeaded(on: boolean): Promise<string>
  setBrowserDomains(domains: string): Promise<string>
  findBrowserRelease(): Promise<string>
  installBrowser(version: string): Promise<string>
  checkBrowser(): Promise<string>
  computerPage(): string
  setComputer(on: boolean): Promise<string>
  setComputerAuto(on: boolean): void
  findComputerRelease(): Promise<string>
  installComputer(version: string): Promise<string>
  checkComputer(): Promise<string>
  connectionsPage(): Promise<string>
  connectApp(id: string, fields: string): Promise<string>
  cancelConnect(): Promise<string>
  disconnectApp(id: string): Promise<string>
  appIcon(domain: string): Promise<string>
  mcpServers(): Promise<string>
  addMcpServer(typed: string): Promise<string>
  removeMcpServer(name: string): Promise<string>
  sourceControlPage(project: string): string
  setSourceControlSwitch(project: string, which: string, on: boolean): void
  setSourceControlWriting(project: string, writing: string): void
  setReviewThread(project: string, thread: string): void
  setSourceControlWriter(project: string, provider: string, model: string): void
  setReviewer(project: string, provider: string, model: string): void
  resetSourceControl(project: string): void
  sourceControlModels(): Promise<string>
  sourceControlTools(): Promise<string>
  installSourceControlTool(name: string): Promise<string>
  linearAccount(): Promise<string>
  connectLinear(key: string): Promise<string>
  disconnectLinear(): Promise<string>
  savedMachines(): string
  machineAddressProblem(target: string): string | null
  addMachine(target: string, label: string): void
  setMachineEnabled(id: string, on: boolean): void
  removeMachine(id: string): void
  reconnectMachine(id: string): void
  sharingPage(): Promise<string>
  setSharing(on: boolean): Promise<string>
  setReportAddress(address: string): Promise<string>
  recordedPage(): Promise<string>
  clearRecorded(): Promise<string>
  sendReport(text: string, attach: boolean): Promise<string>
  profilePage(): string
  setProfileName(name: string): void
  clearProfilePictures(): void
  checkPicture(which: string, path: string): string
  keepPicture(which: string, path: string, zoom: number, x: number, y: number): Promise<string>
  fileTree(root: string, expanded: string[]): Promise<string>
  openFile(path: string): Promise<string>
  fileState(path: string): Promise<string>
  openApps(): Promise<string>
  openInApp(path: string, app: string): void
  NativeHistory: new (root: string) => {
    refresh(): Promise<string>
    view(): string
    commitFiles(hash: string): Promise<string>
    diff(ask: string): Promise<string>
    discardQuestion(paths: string[]): string
    workMove(kind: string, paths: string[]): Promise<string>
    commit(message: string): Promise<string>
  }
  suggestMessage(root: string, pr: boolean, base: string, branch: string): Promise<string>
  NativeRepository: new (root: string) => {
    overview(askGithub: boolean): Promise<string>
    sync(wanted: string): Promise<string>
    checkOut(branch: string, pr: number | null): Promise<string>
    openPull(draft: string): Promise<string>
    pulls(closed: boolean): Promise<string>
    pull(id: number): Promise<string>
    setPullOpen(id: number, open: boolean): Promise<string>
    comment(id: number, text: string): Promise<string>
    prepareMerge(id: number): Promise<string>
    merge(id: number, headline: string, body: string, auto: boolean): Promise<string>
    issues(closed: boolean): Promise<string>
    issue(id: number): Promise<string>
    createIssue(title: string): Promise<string>
    setIssueOpen(id: number, open: boolean): Promise<string>
    runs(target: string | null): Promise<string>
    run(target: string | null, id: number): Promise<string>
    jobLog(target: string | null, job: number): Promise<string>
    changeRun(target: string | null, id: number, wanted: string): Promise<string>
    releases(): Promise<string>
    reviewPane(id: number, head: string): Promise<string>
    startReview(id: number): Promise<string>
    stopReview(id: number): Promise<string>
    sendFindings(id: number, chosen: number[]): Promise<string>
    explain(id: number): Promise<string>
    watched(): string
    watch(typed: string): string
    unwatch(repo: string): void
  }
  linearConnected(): Promise<string>
  linearAssigned(): Promise<string>
  usagePage(ask: string): Promise<string>
  charactersOffered(): string
  characterFrames(name: string, animation: string): Promise<string>
  watchPairing(onChanges: (json: string) => void): void
  NativePairing: new (folder: string) => {
    read(): Promise<string>
    pair(name: string, code: string, remote: string): Promise<string>
    connect(): Promise<string>
    disconnect(): Promise<string>
    send(text: string): Promise<string>
    dismissNotes(): Promise<string>
  }
  NativeExplore: new () => { page(): string; run(command: string): Promise<string>; question(action: string): string }
  usageVersion(): number
  openTrace(thread: string): {
    refresh(running: boolean): Promise<string>
    view(ask: string): string
    detail(index: number): string
  }
  summariseFrames(intervals: number[]): string
  appLog(): string
  clearAppLog(): void
  devServerState(folder: string): string
  toggleDevServer(folder: string): void
  openTerminal(
    dir: string,
    columns: number,
    lines: number,
    command: string | null,
    onUpdates: (json: string) => void,
  ): {
    press(key: string): boolean
    resize(columns: number, lines: number): void
    scroll(lines: number): void
    lines(): string
    ended(): boolean
    close(): void
  }
  providersPage(): Promise<string>
  saveProviderKey(provider: string, key: string): Promise<string>
  deleteProviderKey(provider: string): Promise<string>
  keyPool(provider: string): Promise<string>
  addExtraKey(provider: string, label: string, key: string): Promise<string>
  removeExtraKey(provider: string, keyId: string): Promise<string>
  setKeyOrder(provider: string, order: string): Promise<string>
  resetKeyCooldowns(provider: string): Promise<string>
  customProviders(): Promise<string>
  customFormats(): string
  saveCustomProvider(form: string): Promise<string>
  addCustomModel(provider: string, model: string, context?: number): Promise<string>
  removeCustomModel(provider: string, model: string): Promise<string>
  removeCustomProvider(provider: string): Promise<string>
  routingPage(): Promise<string>
  routingModels(): Promise<string>
  setRoutingSwitch(which: string, on: boolean): Promise<string>
  setRoutingModel(slot: string, model?: string): Promise<string>
  codingAgents(): Promise<string>
  checkAgent(id: string, thorough: boolean): Promise<string>
  signInAgent(id: string, method: string): Promise<string>
  setUpAgent(id: string): Promise<string>
  agentProgress(id: string): string | null
  testAgent(id: string): Promise<string>
  agentLog(): string
  stopAgents(): number
  machinesList(): string
  machinesOnScreen(on: boolean): void
  machineRun(machine: string, workspace: string, prompt: string): string
  machineAnswer(machine: string, thread: string, id: string, allow: boolean): void
  machineOpenPane(machine: string, workspace: string, command: string): string
  machineType(machine: string, pane: string, line: string): void
  machineClosePane(machine: string, pane: string): void
}

export const start = native.start
export const shutdown = native.shutdown

export function openChat(workspace: string, onUpdates: (batch: ChatUpdate[]) => void) {
  return chatCalls(native.openChat(workspace, json => onUpdates(JSON.parse(json))))
}

function chatCalls(chat: NativeChat) {
  return {
    send: (message: Sent) => chat.send(JSON.stringify(message)),
    sendRaw: (json: string) => chat.send(json),
    cancel: () => chat.cancel(),
    answer: (id: string, allow: boolean) => chat.answer(id, allow),
    items: (): Item[] => JSON.parse(chat.items()),
    open: (thread: string) => chat.open(thread),
    controls: (): Controls => JSON.parse(chat.controls()),
    setMode: (mode: Mode) => chat.setMode(mode),
    setSandbox: (mode: string) => chat.setSandbox(mode),
    setTeam: (on: boolean) => chat.setTeam(on),
    teamOffNeedsOk: () => chat.teamOffNeedsOk(),
    planReady: () => chat.planReady(),
    leavePlan: () => chat.leavePlan(),
    approvePlan: (thinking: Thinking) => chat.approvePlan(thinking),
    lookUpModels: () => chat.lookUpModels(),
    models: (): ModelChoice[] => JSON.parse(chat.models()),
    selectModel: (provider: string, id: string) => chat.selectModel(provider, id),
    suggest: async (text: string, cursor: number): Promise<Suggestion[]> =>
      JSON.parse(await chat.suggest(text, cursor)),
    command: (name: string): Asked | null => JSON.parse(chat.command(name)),
    runAutomation: (name: string, prompt: string, steps: Step[], thinking: Thinking) =>
      chat.runAutomation(name, prompt, JSON.stringify(steps), thinking),
    runScheduled: (name: string, message: string, isNew: boolean, thinking: Thinking) =>
      chat.runScheduled(name, message, isNew, thinking),
    offerResume: () => chat.offerResume(),
    undoLastRun: () => chat.undoLastRun(),
    // Background work and the newest run. Ask on a timer while the chat shows.
    work: (): BackgroundWork | null => JSON.parse(chat.work()),
    jobOutput: (id: string): string => chat.jobOutput(id),
    stopJob: (id: string) => chat.stopJob(id),
    stopSubagent: (id: string) => chat.stopSubagent(id),
    rewind: (index: number) => chat.rewind(index),
    messageText: (index: number) => chat.messageText(index),
    refreshFigures: () => chat.refreshFigures(),
    setFocused: (focused: boolean) => chat.setFocused(focused),
  }
}

export function openApp(workspace: string, onUpdates: (batch: AppUpdate[]) => void) {
  const app = native.openApp(workspace, json => onUpdates(JSON.parse(json)))
  return {
    start: () => app.start(),
    workspace: () => app.workspace(),
    newThread: () => app.newThread(),
    openSaved: (id: string) => app.openSaved(id),
    thread: (id: string) => {
      const chat = app.thread(id)
      return chat ? chatCalls(chat) : null
    },
    listen: (id: string, onChat: (batch: ChatUpdate[]) => void) =>
      app.listen(id, json => onChat(JSON.parse(json))),
    close: (id: string) => app.close(id),
    browse: (folder: string) => app.browse(folder),
    switchProject: (folder: string, leaving?: string) => app.switchProject(folder, leaving),
    goTo: (id: string) => app.goTo(id),
    handOver: async (id: string, text: string) => void (await app.handOver(id, text)),
    offerResumable: (): string[] => JSON.parse(app.offerResumable()),
    sidebar: async (): Promise<Sidebar> => JSON.parse(await app.sidebar()),
    threadRows: async (): Promise<ThreadRow[]> => JSON.parse(await app.threadRows()),
    setBanner: (picture: string | null) => app.setBanner(picture),
    exportTarget: (id: string, zip: boolean): ExportTarget | null => JSON.parse(app.exportTarget(id, zip)),
    export: async (id: string, path: string, zip: boolean) => {
      await app.export(id, path, zip)
    },
  }
}

export const machines = {
  list: (): Machine[] => JSON.parse(native.machinesList()),
  onScreen: native.machinesOnScreen,
  run: native.machineRun,
  answer: native.machineAnswer,
  openPane: native.machineOpenPane,
  type: native.machineType,
  closePane: native.machineClosePane,
}

export const settings = {
  reliability: (): Reliability => JSON.parse(native.reliabilityPage()),
  setAutoRetry: async (on: boolean) => void (await native.setAutoRetry(on)),
  addFallback: async (text: string) => void (await native.addFallback(text)),
  removeFallback: async (index: number) => void (await native.removeFallback(index)),
  setLimit: async (key: string, value: number) => void (await native.setLimit(key, value)),
  fileAccess: (): FileAccess => JSON.parse(native.fileAccessPage()),
  setDefaultSandbox: async (mode: string) => void (await native.setDefaultSandbox(mode)),
  appearance: (): Appearance => JSON.parse(native.appearancePage()),
  setAppearance: (look: Appearance) => native.setAppearance(JSON.stringify(look)),
  layout: (): LayoutPage => JSON.parse(native.layoutPage()),
  setSidebarSide: native.setSidebarSide,
  setShortcut: native.setShortcut,
  resetShortcut: native.resetShortcut,
}

export const providers = {
  page: async (): Promise<Providers> => JSON.parse(await native.providersPage()),
  saveKey: async (provider: string, key: string) => void (await native.saveProviderKey(provider, key)),
  deleteKey: async (provider: string) => void (await native.deleteProviderKey(provider)),
  keyPool: async (provider: string): Promise<KeyPool> => JSON.parse(await native.keyPool(provider)),
  addExtraKey: async (provider: string, label: string, key: string) => void (await native.addExtraKey(provider, label, key)),
  removeExtraKey: async (provider: string, keyId: string) => void (await native.removeExtraKey(provider, keyId)),
  setKeyOrder: async (provider: string, order: string) => void (await native.setKeyOrder(provider, order)),
  resetCooldowns: async (provider: string) => void (await native.resetKeyCooldowns(provider)),
  custom: async (): Promise<CustomProvider[]> => JSON.parse(await native.customProviders()),
  formats: (): { id: string; label: string }[] => JSON.parse(native.customFormats()),
  saveCustom: (form: ProviderForm): Promise<string> => native.saveCustomProvider(JSON.stringify(form)),
  addModel: async (provider: string, model: string, context?: number) => void (await native.addCustomModel(provider, model, context)),
  removeModel: async (provider: string, model: string) => void (await native.removeCustomModel(provider, model)),
  removeCustom: async (provider: string) => void (await native.removeCustomProvider(provider)),
  routing: async (): Promise<Routing> => JSON.parse(await native.routingPage()),
  routingModels: async (): Promise<{ value: string; label: string }[]> => JSON.parse(await native.routingModels()),
  setRoutingSwitch: async (which: 'enabled' | 'auto', on: boolean) => void (await native.setRoutingSwitch(which, on)),
  setRoutingModel: async (slot: string, model?: string) => void (await native.setRoutingModel(slot, model)),
}

export const codingAgents = {
  list: async (): Promise<CodingAgent[]> => JSON.parse(await native.codingAgents()),
  check: async (id: string, thorough: boolean): Promise<AgentAuth> => JSON.parse(await native.checkAgent(id, thorough)),
  signIn: async (id: string, method: string): Promise<AgentAuth> => JSON.parse(await native.signInAgent(id, method)),
  setUp: async (id: string) => void (await native.setUpAgent(id)),
  progress: (id: string): string | null => native.agentProgress(id) ?? null,
  test: async (id: string): Promise<AgentReport> => JSON.parse(await native.testAgent(id)),
  log: (): string[] => JSON.parse(native.agentLog()),
  stop: (): number => native.stopAgents(),
}

export const memory = {
  facts: async (root: string): Promise<MemoryFacts> => JSON.parse(await native.memoryFacts(root)),
  setSwitch: async (root: string, which: 'remember' | 'tidy' | 'extract' | 'refuseSecrets', on: boolean) =>
    void (await native.setMemorySwitch(root, which, on)),
  savePages: async (root: string, pages: MemoryPage[]): Promise<MemoryPage[]> =>
    JSON.parse(await native.saveMemoryPages(root, JSON.stringify(pages))),
  search: async (root: string, query: string): Promise<MemoryHit[]> => JSON.parse(await native.searchMemory(root, query)),
  tidy: async (root: string): Promise<string> => JSON.parse(await native.tidyMemory(root)),
  erase: async (root: string) => void (await native.eraseMemory(root)),
  hindsight: async (): Promise<Hindsight> => JSON.parse(await native.hindsightPage()),
  saveHindsight: async (settings: Hindsight, key: string): Promise<Hindsight> =>
    JSON.parse(await native.saveHindsight(JSON.stringify(settings), key)),
  testHindsight: async (settings: Hindsight): Promise<string> => JSON.parse(await native.testHindsight(JSON.stringify(settings))),
  engine: (): Engine => JSON.parse(native.enginePage()),
  saveEngine: (prefer: string, provider: string, model: string): Promise<string> => native.saveEngine(prefer, provider, model),
  testEngine: (): Promise<string> => native.testEngine(),
}

export const automations = {
  list: (): AutomationRow[] => JSON.parse(native.automationsPage()),
  setEnabled: native.setAutomation,
  delete: native.deleteAutomation,
}

export const tasks = {
  list: (state: TaskState | undefined, query: string): TaskList => JSON.parse(native.tasksPage(state, query)),
  choices: (): TaskChoices => JSON.parse(native.taskChoices()),
  open: (id?: string): TaskForm => JSON.parse(native.openTask(id)),
  savable: (form: TaskForm): boolean => native.taskSavable(JSON.stringify(form)),
  save: (form: TaskForm): TaskForm => JSON.parse(native.saveTask(JSON.stringify(form))),
  review: (form: TaskForm): TaskForm => JSON.parse(native.reviewTask(JSON.stringify(form))),
  setActive: native.setTaskActive,
  runNow: native.runTask,
  delete: native.deleteTask,
  clearEnded: (): number => native.clearEndedTasks(),
}

export const agentBrowser = {
  read: (): BrowserPage => JSON.parse(native.browserPage()),
  setEnabled: async (on: boolean) => void (await native.setBrowser(on)),
  setAuto: native.setBrowserAuto,
  setHeaded: async (on: boolean) => void (await native.setBrowserHeaded(on)),
  setAllowedDomains: async (domains: string) => void (await native.setBrowserDomains(domains)),
  findRelease: async (): Promise<FoundRelease> => JSON.parse(await native.findBrowserRelease()),
  install: (version: string): Promise<string> => native.installBrowser(version),
  check: (): Promise<string> => native.checkBrowser(),
}

export const computerUse = {
  read: (): ComputerPage => JSON.parse(native.computerPage()),
  setEnabled: async (on: boolean) => void (await native.setComputer(on)),
  setAuto: native.setComputerAuto,
  findRelease: async (): Promise<FoundRelease> => JSON.parse(await native.findComputerRelease()),
  install: (version: string): Promise<string> => native.installComputer(version),
  check: (): Promise<string> => native.checkComputer(),
}

export const connections = {
  apps: async (): Promise<ConnectionApp[]> => JSON.parse(await native.connectionsPage()),
  connect: async (id: string, fields: Record<string, string> = {}): Promise<{ tools: number; account: string | null }> =>
    JSON.parse(await native.connectApp(id, JSON.stringify(fields))),
  cancel: async () => void (await native.cancelConnect()),
  disconnect: async (id: string) => void (await native.disconnectApp(id)),
  icon: (domain: string): Promise<string> => native.appIcon(domain),
  servers: async (): Promise<McpServer[]> => JSON.parse(await native.mcpServers()),
  addServer: async (typed: string): Promise<number> => JSON.parse(await native.addMcpServer(typed)),
  removeServer: async (name: string) => void (await native.removeMcpServer(name)),
}

// `project` is a key from the page, empty for all projects.
export const sourceControl = {
  page: (project = ''): SourceControlPage => JSON.parse(native.sourceControlPage(project)),
  setSwitch: (project: string, which: SourceControlSwitch, on: boolean) => native.setSourceControlSwitch(project, which, on),
  setWriting: (project: string, writing: SourceControlPage['writing']) => native.setSourceControlWriting(project, writing),
  setReviewThread: (project: string, thread: SourceControlPage['reviewThread']) => native.setReviewThread(project, thread),
  setWriter: (project: string, pick: ModelPick | null) =>
    native.setSourceControlWriter(project, pick?.provider ?? '', pick?.model ?? ''),
  setReviewer: (project: string, pick: ModelPick) => native.setReviewer(project, pick.provider, pick.model),
  reset: (project: string) => native.resetSourceControl(project),
  models: async (): Promise<(ModelPick & { tools: boolean })[]> => JSON.parse(await native.sourceControlModels()),
  tools: async (): Promise<SourceControlTools> => JSON.parse(await native.sourceControlTools()),
  install: (name: string): Promise<string> => native.installSourceControlTool(name),
  linearAccount: async (): Promise<string | null> => JSON.parse(await native.linearAccount()),
  connectLinear: async (key: string): Promise<string> => JSON.parse(await native.connectLinear(key)),
  disconnectLinear: async () => void (await native.disconnectLinear()),
}

export const savedMachines = {
  list: (): SavedMachine[] => JSON.parse(native.savedMachines()),
  addressProblem: (target: string): string | null => native.machineAddressProblem(target) ?? null,
  add: (target: string, label = '') => native.addMachine(target, label),
  setEnabled: (id: string, on: boolean) => native.setMachineEnabled(id, on),
  remove: (id: string) => native.removeMachine(id),
  reconnect: (id: string) => native.reconnectMachine(id),
}

export const diagnostics = {
  sharing: async (): Promise<Sharing> => JSON.parse(await native.sharingPage()),
  setSharing: async (on: boolean) => void (await native.setSharing(on)),
  setAddress: async (address: string) => void (await native.setReportAddress(address)),
  recorded: async (): Promise<Recorded> => JSON.parse(await native.recordedPage()),
  clear: async () => void (await native.clearRecorded()),
  send: (text: string, attach: boolean): Promise<string> => native.sendReport(text, attach),
}

export const profile = {
  page: (): Profile => JSON.parse(native.profilePage()),
  setName: (name: string) => native.setProfileName(name),
  clearPictures: () => native.clearProfilePictures(),
  check: (which: PictureKind, path: string): Picture => JSON.parse(native.checkPicture(which, path)),
  // `zoom` is how many times smaller than the biggest frame that fits; `x` and `y` are its centre in picture pixels.
  keep: async (which: PictureKind, path: string, zoom: number, x: number, y: number) =>
    void (await native.keepPicture(which, path, zoom, x, y)),
}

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
    pulls: (closed = false) => asked<Listing<PullRow>>(repo.pulls(closed)),
    pull: (id: number) => asked<PullDetail>(repo.pull(id)),
    setPullOpen: (id: number, open: boolean) => done(repo.setPullOpen(id, open)),
    comment: (id: number, text: string) => done(repo.comment(id, text)),
    prepareMerge: (id: number) => asked<MergeMessage>(repo.prepareMerge(id)),
    merge: (id: number, headline: string, body: string, auto: boolean) => asked<string>(repo.merge(id, headline, body, auto)),
    issues: (closed = false) => asked<Listing<IssueRow>>(repo.issues(closed)),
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

// The mini characters. The frames are PNG files, each shown for `ms`.
export const characters = {
  offered: (): { names: string[]; animations: string[] } => JSON.parse(native.charactersOffered()),
  frames: async (name: string, animation: string): Promise<{ paths: string[]; ms: number }> => JSON.parse(await native.characterFrames(name, animation)),
}

// Working with a partner on one folder's project. `watchPairing` calls back when a page should be read again.
export const watchPairing = (changed: () => void) => native.watchPairing(() => changed())
export const pairing = (folder: string) => {
  const held = new native.NativePairing(folder)
  const asked = async (answer: Promise<string>): Promise<Pairing> => JSON.parse(await answer)
  return {
    read: () => asked(held.read()),
    pair: (name: string, code: string, remote = '') => asked(held.pair(name, code, remote)),
    connect: () => asked(held.connect()),
    disconnect: () => asked(held.disconnect()),
    send: (text: string) => asked(held.send(text)),
    dismissNotes: () => asked(held.dismissNotes()),
  }
}

// Shared projects. `run` does one thing and gives the page; a sign-in is `beginSignIn`, the page's `waiting`
// address opened in a browser, then `finishSignIn`.
export const explore = () => {
  const held = new native.NativeExplore()
  return {
    page: (): ExplorePage => JSON.parse(held.page()),
    run: async (command: ExploreCommand): Promise<ExplorePage> => JSON.parse(await held.run(JSON.stringify(command))),
    question: (action: ProjectAction): ProjectQuestion | null => JSON.parse(held.question(JSON.stringify(action))),
  }
}

// The Usage page. Read it again when `version` changes.
export const usage = {
  page: async (ask: UsageAsk): Promise<UsagePage> => JSON.parse(await native.usagePage(JSON.stringify(ask))),
  version: (): number => native.usageVersion(),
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
