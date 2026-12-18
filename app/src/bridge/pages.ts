// The pages of their own: characters, working with a partner, shared projects and usage.
import type { UsageAsk, UsagePage } from './types/usage'
import type { Crowd, Directory, ExploreCommand, ExplorePage, ProjectAction, ProjectQuestion } from './types/explore'
import type { InviteOffer, Pairing } from './types/pairing'
import { native } from './native'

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
    allowMerge: () => asked(held.allowMerge()),
    invite: (name: string) => asked(held.invite(name)),
    revoke: (id: string) => asked(held.revoke(id)),
    /** What a pasted link offers, or why it is not an invitation. */
    preview: (link: string): { ok: InviteOffer } | { problem: string } => JSON.parse(held.preview(link)),
    join: (name: string, link: string) => asked(held.join(name, link)),
  }
}

// Shared projects. `run` does one thing and gives the page; a sign-in is `beginSignIn`, the page's `waiting`
// address opened in a browser, then `finishSignIn`.
export const explore = () => {
  const held = new native.NativeExplore()
  return {
    page: (): ExplorePage => JSON.parse(held.page()),
    /** The Multiplayer page's people: your projects, friends and requests. */
    crowd: (): Crowd => JSON.parse(held.crowd()),
    people: (): Directory => JSON.parse(held.people()),
    run: async (command: ExploreCommand): Promise<ExplorePage> => JSON.parse(await held.run(JSON.stringify(command))),
    question: (action: ProjectAction): ProjectQuestion | null => JSON.parse(held.question(JSON.stringify(action))),
  }
}

// The Usage page. Read it again when `version` changes.
export const usage = {
  page: async (ask: UsageAsk): Promise<UsagePage> => JSON.parse(await native.usagePage(JSON.stringify(ask))),
  version: (): number => native.usageVersion(),
  /** Reads the coding agents' limits again now, from each agent's own source. */
  refreshLimits: async (): Promise<void> => { await native.usageRefreshLimits() },
}
