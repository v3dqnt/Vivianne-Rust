// The settings pages.
import type { Appearance, FileAccess, GithubDevice, LayoutPage, Reliability, ToolProfile, UpdateStatus } from './types/settings'
import type { Mode } from './types/chat'
import type { ConnectionApp, McpServer } from './types/connections'
import type { SkillRow } from './types/skills'
import type { Picture, PictureKind, Profile, Recorded, Sharing } from './types/diagnostics'
import type { DevicesPage } from './types/devices'
import type { BotApps, Hand, KnownFact, SuperbotPage } from './types/superbot'
import type { ConfigHost, MachineCheck, SavedMachine } from './types/savedMachines'
import type { ModelPick, SourceControlPage, SourceControlSwitch, SourceControlTools } from './types/sourceControl'
import type { BrowserPage, ComputerPage, FoundRelease } from './types/operate'
import type { AutomationRow, TaskChoices, TaskForm, TaskList, TaskState } from './types/automations'
import type { AdvisorsPage, AgentAuth, AgentReport, AgentSession, CodingAgent, CustomProvider, KeyPool, MediaPicks, MediaService, ProviderForm, Providers, Effort, Routing, Sorter, Sorters, TriedRequest } from './types/providers'
import type { MemoryFacts, MemoryHit } from './types/memory'
import { native } from './native'

export const settings = {
  reliability: (): Reliability => JSON.parse(native.reliabilityPage()),
  setFailureRule: async (id: string, retries: number, wait: number, then: string) => void (await native.setFailureRule(id, retries, wait, then)),
  addFailureRuleModel: async (id: string, text: string) => void (await native.addFailureRuleModel(id, text)),
  removeFailureRuleModel: async (id: string, index: number) => void (await native.removeFailureRuleModel(id, index)),
  resetFailureRules: async () => void (await native.resetFailureRules()),
  setArchiveOldThreads: async (on: boolean) => void (await native.setArchiveOldThreads(on)),
  restoreArchivedThread: async (id: string) => void (await native.restoreArchivedThread(id)),
  setEconomyTools: async (on: boolean) => void (await native.setEconomyTools(on)),
  setToolProfile: async (profile: ToolProfile) => void (await native.setToolProfile(profile)),
  setStartMode: async (mode: Mode) => void (await native.setStartMode(mode)),
  setReflectOnUse: async (on: boolean) => void (await native.setReflectOnUse(on)),
  setHivemind: async (on: boolean) => void (await native.setHivemind(on)),
  setHivemindModel: async (text: string) => void (await native.setHivemindModel(text)),
  exportHivemind: (): string => native.exportHivemind(),
  setWatch: async (on: boolean) => void (await native.setWatch(on)),
  setWatchLedger: async (on: boolean) => void (await native.setWatchLedger(on)),
  setProfiler: async (on: boolean) => void (await native.setProfiler(on)),
  setToolTuning: async (on: boolean) => void (await native.setToolTuning(on)),
  setToolTuningModel: async (text: string) => void (await native.setToolTuningModel(text)),
  revertTunedTool: async (tool: string) => void (await native.revertTunedTool(tool)),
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

export const updates = {
  status: (): UpdateStatus => JSON.parse(native.updateStatus()),
  check: async () => void (await native.checkForUpdate()),
  download: async () => void (await native.downloadUpdate()),
  openInstaller: () => native.openUpdateInstaller(),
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
  media: async (): Promise<MediaService[]> => JSON.parse(await native.mediaServices()),
  saveMediaKey: async (service: string, key: string) => void (await native.saveMediaKey(service, key)),
  deleteMediaKey: async (service: string) => void (await native.deleteMediaKey(service)),
  mediaPicks: async (): Promise<MediaPicks> => JSON.parse(await native.mediaPicks()),
  setMediaPick: async (kind: string, service: string, model: string) => void (await native.setMediaPick(kind, service, model)),
  advisors: async (): Promise<AdvisorsPage> => JSON.parse(await native.advisorsPage()),
  setAdvisor: async (model: string | null) => void (await native.setAdvisor(model ?? undefined)),
  addCouncilMember: async (kind: 'api' | 'acp', value: string) => void (await native.addCouncilMember(kind, value)),
  removeCouncilMember: async (kind: 'api' | 'acp', value: string) => void (await native.removeCouncilMember(kind, value)),
  routingModels: async (): Promise<{ value: string; label: string }[]> => JSON.parse(await native.routingModels()),
  setRoutingSwitch: async (which: 'enabled' | 'auto' | 'thinking', on: boolean) => void (await native.setRoutingSwitch(which, on)),
  setRoutingModel: async (slot: string, model?: string) => void (await native.setRoutingModel(slot, model)),
  setRoutingSorter: async (sorter: Sorter) => void (await native.setRoutingSorter(sorter)),
  setRoutingCondition: async (at: number | null, when: string, model: string, thinking: Effort | null) =>
    void (await native.setRoutingCondition(at ?? undefined, when, model, thinking ?? undefined)),
  removeRoutingCondition: async (at: number) => void (await native.removeRoutingCondition(at)),
  routingSorters: async (): Promise<Sorters> => JSON.parse(await native.routingSorters()),
  setJevKey: async (key: string) => void (await native.setJevKey(key)),
  installLaya: () => native.installLaya(),
  setLayaEnabled: async (on: boolean) => void (await native.setLayaEnabled(on)),
  tryRouting: async (text: string): Promise<TriedRequest> => JSON.parse(await native.tryRouting(text)),
}

/** Signing in to GitHub with a code entered on github.com (the device flow). Nothing secret reaches this side. */
export const github = {
  /** Whether this build has a GitHub App to sign in through. */
  configured: (): boolean => native.githubConfigured(),
  /** The login name signed in, or null. */
  account: async (): Promise<string | null> => JSON.parse(await native.githubAccount()),
  /** Asks GitHub for the code to show. */
  begin: async (): Promise<GithubDevice> => JSON.parse(await native.githubBegin()),
  /** Waits for the code to be approved on github.com; the login name. */
  /** Waits for the code `begin` gave to be approved on github.com; the login name. */
  finish: async (): Promise<string> => JSON.parse(await native.githubFinish()),
  /** Stops waiting. */
  cancel: (): void => native.githubCancel(),
  signOut: async (): Promise<void> => void (await native.githubSignOut()),
}

/** The first-run walk-through: whether it is over, and ending it (finished or skipped). */
export const onboarding = {
  done: (): boolean => native.onboarded(),
  finish: (): void => native.setOnboarded(true),
}

export const codingAgents = {
  autoImport: (): boolean => native.autoImportOn(),
  setAutoImport: (on: boolean): void => native.setAutoImport(on),
  /** The sessions the agent remembers for this folder. */
  sessions: async (id: string, folder: string): Promise<AgentSession[]> => JSON.parse(await native.agentSessions(id, folder)),
  /** Brings one in as a thread of this folder; the thread's id. */
  importSession: (id: string, session: AgentSession, folder: string): Promise<string> => native.importSession(id, session.id, session.title, folder),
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
  setSwitch: async (root: string, which: 'remember' | 'extract', on: boolean) =>
    void (await native.setMemorySwitch(root, which, on)),
  /** Of the person and of the project; the newest when `query` is empty. */
  search: async (root: string, query: string): Promise<MemoryHit[]> => JSON.parse(await native.searchMemory(root, query)),
  forget: async (root: string, id: string) => void (await native.forgetOneMemory(root, id)),
  erase: async (root: string, whose: 'you' | 'project') => void (await native.eraseMemory(root, whose)),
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
  setYours: async (on: boolean) => void (await native.setBrowserYours(on)),
  choose: native.chooseBrowser,
  findRelease: async (): Promise<FoundRelease> => JSON.parse(await native.findBrowserRelease()),
  install: (version: string): Promise<string> => native.installBrowser(version),
  check: (): Promise<string> => native.checkBrowser(),
}

export const computerUse = {
  read: (): ComputerPage => JSON.parse(native.computerPage()),
  setEnabled: async (on: boolean) => void (await native.setComputer(on)),
  setAuto: native.setComputerAuto,
  setShortcut: native.setComputerShortcut,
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
  rename: (id: string, label: string) => native.renameMachine(id, label),
  configHosts: (): ConfigHost[] => JSON.parse(native.sshConfigHosts()),
  check: async (target: string, trustNewKey = false): Promise<MachineCheck> => JSON.parse(await native.checkMachine(target, trustNewKey)),
  installPlan: async (target: string): Promise<InstallPlan> => JSON.parse(await native.installPlan(target)),
  install: (target: string): Promise<string> => native.installViv(target),
  reconnect: (id: string) => native.reconnectMachine(id),
}

export const devices = {
  page: async (): Promise<DevicesPage> => JSON.parse(await native.devicesPage()),
  setWorks: async (on: boolean) => void (await native.setPhoneWork(on)),
  setSync: async (on: boolean) => void (await native.setSync(on)),
  syncNow: (): Promise<string> => native.syncNow(),
  remove: async (phone: string) => void (await native.removePhone(phone)),
  allow: async (phone: string) => void (await native.allowPhone(phone)),
}

export const superbot = {
  page: async (): Promise<SuperbotPage> => JSON.parse(await native.superbotPage()),
  open: (id: string | null): Promise<string> => native.superbotOpen(id),
  setHand: async (thread: string, hand: Hand) => void (await native.superbotHand(thread, JSON.stringify(hand))),
  answer: async (work: string, ask: string, say: 'allow' | 'always' | 'refuse') => void (await native.superbotAnswer(work, ask, say)),
  stop: async (work: string) => void (await native.superbotStop(work)),
  /** It ended and needs nothing more. */
  settle: async (work: string) => void (await native.superbotSettle(work)),
  memory: async (part: 'life' | 'code'): Promise<KnownFact[]> => JSON.parse(await native.superbotMemory(part)),
  forget: async (part: 'life' | 'code', id: string) => void (await native.superbotForget(part, id)),
  apps: async (query: string): Promise<BotApps> => JSON.parse(await native.superbotApps(query)),
  /** Answers the address where the person signs in to the app. */
  connect: (app: string): Promise<string> => native.superbotConnect(app),
  disconnect: async (app: string) => void (await native.superbotDisconnect(app)),
  setSync: async (on: boolean) => void (await native.setSync(on)),
}

export type SuperbotCalls = typeof superbot

export const diagnostics = {
  version: (): string => native.appVersion(),
  sharing: async (): Promise<Sharing> => JSON.parse(await native.sharingPage()),
  setSharing: async (on: boolean) => void (await native.setSharing(on)),
  setAddress: async (address: string) => void (await native.setReportAddress(address)),
  recorded: async (): Promise<Recorded> => JSON.parse(await native.recordedPage()),
  clear: async () => void (await native.clearRecorded()),
  send: (text: string, attach: boolean): Promise<string> => native.sendReport(text, attach),
}

export const skills = {
  /** Every skill found: Vivianne's own, the folder's, Claude Code's and its plugins'. */
  page: (workspace?: string): SkillRow[] => JSON.parse(native.skillsPage(workspace ?? null)),
  /** The skills that fit some words, best first: the ranking the agent's own search uses. */
  search: (query: string, workspace?: string): SkillRow[] => JSON.parse(native.skillsSearch(workspace ?? null, query)),
  setEnabled: (name: string, on: boolean) => native.setSkillEnabled(name, on),
}

export const profile = {
  page: (): Profile => JSON.parse(native.profilePage()),
  setName: (name: string) => native.setProfileName(name),
  setBio: (bio: string) => native.setProfileBio(bio),
  clearPictures: () => native.clearProfilePictures(),
  check: (which: PictureKind, path: string): Picture => JSON.parse(native.checkPicture(which, path)),
  // `zoom` is how many times smaller than the biggest frame that fits; `x` and `y` are its centre in picture pixels.
  keep: async (which: PictureKind, path: string, zoom: number, x: number, y: number) =>
    void (await native.keepPicture(which, path, zoom, x, y)),
}
