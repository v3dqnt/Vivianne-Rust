// The one place the interface meets the Rust add-on: loading it, and JSON in and out.
import type { Asked, ChatUpdate, Controls, Item, Mode, ModelChoice, Sent, Step, Suggestion, Thinking } from './types/chat'

export type * from './types/chat'

interface NativeChat {
  send(json: string): void
  cancel(): void
  answer(id: string, allow: boolean): boolean
  items(): string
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

const native = require('../../native/vivianne.node') as {
  start(helperPath: string): void
  shutdown(): void
  openChat(workspace: string, onUpdates: (json: string) => void): NativeChat
}

export const start = native.start
export const shutdown = native.shutdown

export function openChat(workspace: string, onUpdates: (batch: ChatUpdate[]) => void) {
  const chat = native.openChat(workspace, json => onUpdates(JSON.parse(json)))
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
    rewind: (index: number) => chat.rewind(index),
    messageText: (index: number) => chat.messageText(index),
    refreshFigures: () => chat.refreshFigures(),
    setFocused: (focused: boolean) => chat.setFocused(focused),
  }
}
