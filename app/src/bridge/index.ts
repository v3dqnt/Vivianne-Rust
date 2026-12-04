// The one place the interface meets the Rust add-on: loading it, and JSON in and out.
import type { ChatUpdate, Item, Sent } from './types/chat'

export type { ChatUpdate, Item, Sent } from './types/chat'

interface NativeChat {
  send(json: string): void
  cancel(): void
  answer(id: string, allow: boolean): boolean
  items(): string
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
  }
}
