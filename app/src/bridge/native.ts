// Loading the Rust add-on, and the shapes of what it gives. Only the other files here use it.
import { native as nativeFile } from './where'

export interface NativeChat {
  send(json: string): string
  cancel(): void
  /** Says a queued message to the run now. `false` if it could not be. */
  readNow(id: number): boolean
  /** Takes a queued message back. */
  unqueue(id: number): boolean
  answer(id: string, allow: boolean): boolean
  /** `null` once taken, else why the answer was refused; the question stays open. */
  answerQuestions(id: string, answer: string): string | null
  items(): string
  work(): string
  jobOutput(id: string): string
  stopJob(id: string): void
  stopSubagent(id: string): void
  open(thread: string): void
  controls(): string
  setMode(mode: string): void
  setSandbox(mode: string): void
  agentModels(): Promise<string>
  forgetMemory(id: string): Promise<string>
  setAgentModel(id: string): void
  setTeam(on: boolean): void
  teamOffNeedsOk(): boolean
  planReady(): boolean
  leavePlan(): void
  saveCall(call: string): string
  approvePlan(thinking: string): void
  lookUpModels(): void
  models(): string
  selectModel(provider: string, id: string, agentModel?: string): void
  suggest(text: string, cursor: number): Promise<string>
  command(name: string): string
  runAutomation(name: string, prompt: string, steps: string, thinking: string): void
  runScheduled(name: string, message: string, isNew: boolean, thinking: string): void
  offerResume(): void
  signedIn(name: string): void
  undoLastRun(): void
  rewind(index: number): void
  rememberComposer(draft: string, thinking: string, chose: boolean): void
  restoreComposer(): string
  undoPreview(kind: string, index: number): Promise<string>
  undoDiff(kind: string, index: number, path: string): Promise<string>
  undoApply(kind: string, index: number, paths: string[], cut: boolean): void
  messageText(index: number): string | null
  refreshFigures(): void
  setFocused(focused: boolean): void
}

export interface NativeApp {
  start(): void
  workspace(): string
  newThread(): string
  firstThread(): string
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

// A path built at run time, so that a compiled program loads the file beside it and does not carry a copy.
export const native = require(nativeFile('vivianne.node')) as {
  themeLook(systemDark: boolean): string
  fontFiles(): Buffer[]
  start(helperPath: string): void
  shownMessage(text: string, revealed: boolean): string
  replyParts(reply: string): string
  composerChoices(): Promise<string>
  attachedFiles(paths: string[]): Promise<string>
  shutdown(): void
  watchWindow(): void
  showWindow(): boolean
  recordCrash(message: string, location: string, backtrace: string): void
  openChat(workspace: string, onUpdates: (json: string) => void): NativeChat
  openApp(workspace: string, onUpdates: (json: string) => void): NativeApp
  updateStatus(): string
  checkForUpdate(): Promise<string>
  downloadUpdate(): Promise<string>
  openUpdateInstaller(): void
  reliabilityPage(): string
  setFailureRule(id: string, retries: number, wait: number, then: string): Promise<string>
  addFailureRuleModel(id: string, text: string): Promise<string>
  removeFailureRuleModel(id: string, index: number): Promise<string>
  resetFailureRules(): Promise<string>
  setArchiveOldThreads(on: boolean): Promise<string>
  restoreArchivedThread(id: string): Promise<string>
  setReflectOnUse(on: boolean): Promise<string>
  setEconomyTools(on: boolean): Promise<string>
  setToolProfile(profile: string): Promise<string>
  setStartMode(mode: string): Promise<string>
  setHivemind(on: boolean): Promise<string>
  setHivemindModel(text: string): Promise<string>
  exportHivemind(): string
  setToolTuning(on: boolean): Promise<string>
  setWatch(on: boolean): Promise<string>
  setWatchLedger(on: boolean): Promise<string>
  setProfiler(on: boolean): Promise<string>
  setToolTuningModel(text: string): Promise<string>
  revertTunedTool(tool: string): Promise<string>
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
  searchMemory(root: string, query: string): Promise<string>
  forgetOneMemory(root: string, id: string): Promise<string>
  eraseMemory(root: string, whose: string): Promise<string>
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
  setBrowserYours(on: boolean): Promise<string>
  chooseBrowser(name: string): void
  findBrowserRelease(): Promise<string>
  installBrowser(version: string): Promise<string>
  checkBrowser(): Promise<string>
  computerPage(): string
  setComputer(on: boolean): Promise<string>
  setComputerAuto(on: boolean): void
  setComputerShortcut(keys: string): void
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
  devicesPage(): Promise<string>
  setPhoneWork(on: boolean): Promise<string>
  setSync(on: boolean): Promise<string>
  syncNow(): Promise<string>
  removePhone(id: string): Promise<string>
  allowPhone(id: string): Promise<string>
  superbotPage(): Promise<string>
  /** Opens one of the bot's conversations, or a new one, as a thread this window can show. Answers the thread's id. */
  superbotOpen(id: string | null): Promise<string>
  superbotHand(thread: string, hand: string): Promise<string>
  superbotAnswer(work: string, ask: string, say: string): Promise<string>
  superbotStop(work: string): Promise<string>
  superbotSettle(work: string): Promise<string>
  superbotMemory(part: string): Promise<string>
  superbotForget(part: string, id: string): Promise<string>
  superbotApps(query: string): Promise<string>
  superbotConnect(app: string): Promise<string>
  superbotDisconnect(app: string): Promise<string>
  setMachineEnabled(id: string, on: boolean): void
  removeMachine(id: string): void
  reconnectMachine(id: string): void
  renameMachine(id: string, label: string): void
  sshConfigHosts(): string
  checkMachine(target: string, trustNewKey: boolean): Promise<string>
  installPlan(target: string): Promise<string>
  installViv(target: string): Promise<string>
  autoImport(workspace: string): Promise<string>
  autoImportOn(): boolean
  /** Whether the first-run walk-through is over. */
  onboarded(): boolean
  githubConfigured(): boolean
  githubAccount(): Promise<string>
  githubBegin(): Promise<string>
  githubFinish(): Promise<string>
  githubCancel(): void
  githubSignOut(): Promise<string>
  setOnboarded(done: boolean): void
  setAutoImport(on: boolean): void
  agentSessions(agent: string, workspace: string): Promise<string>
  importSession(agent: string, session: string, title: string, workspace: string): Promise<string>
  sharingPage(): Promise<string>
  skillsPage(workspace?: string | null): string
  skillsSearch(workspace: string | null, query: string): string
  setSkillEnabled(name: string, on: boolean): void
  setSharing(on: boolean): Promise<string>
  setReportAddress(address: string): Promise<string>
  recordedPage(): Promise<string>
  clearRecorded(): Promise<string>
  sendReport(text: string, attach: boolean): Promise<string>
  appVersion(): string
  profilePage(): string
  setProfileName(name: string): void
  setProfileBio(bio: string): void
  clearProfilePictures(): void
  checkPicture(which: string, path: string): string
  keepPicture(which: string, path: string, zoom: number, x: number, y: number): Promise<string>
  fileTree(root: string, expanded: string[]): Promise<string>
  openFile(path: string): Promise<string>
  openMedia(path: string, showInFolder: boolean): void
  fileState(path: string): Promise<string>
  openApps(): Promise<string>
  appPanels(): Promise<string>
  appList(): Promise<string>
  appPanelPress(app: string, card: string, action: string): Promise<string>
  openInApp(path: string, app: string): void
  copyText(text: string): Promise<string>
  openAddress(address: string): void
  NativeHistory: new (root: string) => {
    refresh(): Promise<string>
    view(): string
    commitFiles(hash: string): Promise<string>
    diff(ask: string): Promise<string>
    discardQuestion(paths: string[]): string
    workMove(kind: string, paths: string[]): Promise<string>
    commit(message: string): Promise<string>
  }
  NativeGit: new (root: string) => {
    open(scope: string): Promise<string>
    more(): Promise<string>
    refresh(): Promise<string>
    search(typed: string): Promise<string>
    extent(): string
    rows(from: number, count: number): string
    place(oid: string): string
    listed(): string
    details(oid: string, against: number): Promise<string>
    containing(oid: string): Promise<string>
    patch(ask: string): Promise<string>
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
  NativeDeveloper: new (root: string) => {
    workingPane(): Promise<string>
    workingReview(files: string, thread: string): Promise<string>
    workingStop(): Promise<string>
    inspect(): Promise<string>
    handover(ask: string): Promise<string>
    submitReview(id: number, review: string): Promise<string>
    createIssueWith(issue: string): Promise<string>
    editIssue(id: number, edit: string): Promise<string>
    labels(): Promise<string>
    assignable(): Promise<string>
    makeLabel(name: string): Promise<string>
    branchName(id: number, title: string): string
    startBranch(name: string): Promise<string>
  }
  keptGet(scope: string): string
  keptPut(scope: string, value: string): Promise<string>
  diffSideBySide(): boolean
  setDiffSideBySide(on: boolean): void
  usagePage(ask: string): Promise<string>
  usageRefreshLimits(): Promise<string>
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
    allowMerge(): Promise<string>
    invite(name: string): Promise<string>
    revoke(id: string): Promise<string>
    preview(link: string): string
    join(name: string, link: string): Promise<string>
  }
  NativeExplore: new () => { page(): string; crowd(): string; people(): string; run(command: string): Promise<string>; question(action: string): string }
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
  mediaServices(): Promise<string>
  saveMediaKey(service: string, key: string): Promise<string>
  deleteMediaKey(service: string): Promise<string>
  mediaPicks(): Promise<string>
  setMediaPick(kind: string, service: string, model: string): Promise<string>
  routingPage(): Promise<string>
  routingModels(): Promise<string>
  setRoutingSwitch(which: string, on: boolean): Promise<string>
  setRoutingModel(slot: string, model?: string): Promise<string>
  setRoutingSorter(sorter: string): Promise<string>
  setRoutingCondition(at: number | undefined, when: string, model: string, thinking?: string): Promise<string>
  removeRoutingCondition(at: number): Promise<string>
  routingSorters(): Promise<string>
  setJevKey(key: string): Promise<string>
  installLaya(): void
  setLayaEnabled(on: boolean): Promise<string>
  tryRouting(text: string): Promise<string>
  advisorsPage(): Promise<string>
  setAdvisor(model?: string): Promise<string>
  addCouncilMember(kind: string, value: string): Promise<string>
  removeCouncilMember(kind: string, value: string): Promise<string>
  codingAgents(): Promise<string>
  checkAgent(id: string, thorough: boolean): Promise<string>
  signInAgent(id: string, method: string): Promise<string>
  setUpAgent(id: string): Promise<string>
  agentProgress(id: string): string | null
  testAgent(id: string): Promise<string>
  agentLog(): string
  stopAgents(): number
  machinesList(): string
  threadInfo(id: string): string | null
  machinesOnScreen(on: boolean): void
  machineRun(machine: string, workspace: string, prompt: string): string
  machineAnswer(machine: string, thread: string, id: string, allow: boolean): void
  machineOpenPane(machine: string, workspace: string, command: string): string
  machineType(machine: string, pane: string, line: string): void
  machineClosePane(machine: string, pane: string): void
  startVoice(kind: string, onEvent: (json: string) => void): void
  stopVoice(): void
  answerVoice(callId: string, text: string): void
  reportVoice(text: string): void
  voiceRunning(): boolean
}
