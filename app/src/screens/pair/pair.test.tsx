// Pair drawn offscreen over a stand-in: no partner is looked for and the clipboard is not touched.
import { expect, test } from 'bun:test'
import type { Pairing } from '../../bridge'
import { mount } from '../../ui/harness'
import { Pair, type PairCalls } from './Pair'

const unpaired: Pairing = { members: [{ name: 'You', you: true, presence: 'online', detail: 'Online' }], paired: false, myCode: 'AB-12', status: 'Not connected', tone: 'idle', connected: false, notes: [], heldMerge: false, chat: [], activity: [], lastSync: null, usage: "Partner's usage: not reported yet", problem: null, invites: [], link: null, project: 'app' }

/** The calls the page makes, written down as they come. */
function standIn(page: Pairing) {
  const asked: unknown[][] = []
  const note = (name: string) => async (...what: unknown[]) => (asked.push([name, ...what]), page)
  const calls = { read: async () => page, pair: note('pair'), connect: note('connect'), disconnect: note('disconnect'), send: note('send'), dismissNotes: note('dismissNotes'), allowMerge: note('allowMerge'), invite: note('invite'), revoke: note('revoke'), join: note('join'),
    preview: (link: string) => (link.startsWith('vivianne://join?') ? { ok: { code: 'c', name: 'Ana', project: 'site', remote: null } } : { problem: 'That is not a Vivianne invitation link.' }) } as unknown as PairCalls
  return { calls, asked }
}

test('before sharing, the page invites by link, checks a pasted link before joining, and keeps codes folded away', async () => {
  const { calls, asked } = standIn(unpaired)
  const copied: string[] = []
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async text => void copied.push(text)} onBack={() => {}} />)
  await screen.shows('Work on app together')
  for (const words of ['Multiplayer', 'Invite someone', 'Join with an invitation', 'Pair with a code instead']) expect(screen.said()).toContain(words)
  expect(await screen.there('pair-copy')).toBe(false)

  await screen.type('pair-name', 's a m')
  await screen.press('mp-invite')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['invite', 'sam'])

  await screen.type('mp-link', 'n o p e')
  await screen.shows('That is not a Vivianne invitation link.')
  expect(await screen.there('mp-join')).toBe(false)

  await screen.press('mp-by-code')
  await screen.press('pair-copy')
  await screen.until(() => copied.length === 1)
  expect(copied).toEqual(['AB-12'])
  await screen.type('pair-code', 'x y')
  await screen.press('pair')
  await screen.until(() => asked.length === 2)
  expect(asked[1]).toEqual(['pair', 'sam', 'xy', ''])
  screen.unmount()
}, 120_000)

test('a waiting invitation shows its link to copy and can be revoked; a good pasted link says who invites', async () => {
  const link = 'vivianne://join?v=1&kind=pair&code=c&token=t'
  const { calls, asked } = standIn({ ...unpaired, link, invites: [{ id: 'abc123def456', project: 'app', expires: Date.now() / 1000 + 7200 }] })
  const copied: string[] = []
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async text => void copied.push(text)} onBack={() => {}} />)
  await screen.shows('Waiting for someone to join app · 2 h left')
  await screen.press('mp-copy-link')
  await screen.until(() => copied.length === 1)
  expect(copied).toEqual([link])
  await screen.press('mp-revoke-abc123def456')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['revoke', 'abc123def456'])
  await screen.type('mp-link', 'vivianne://join?x')
  await screen.shows('Ana invites you to site')
  await screen.press('mp-join')
  await screen.until(() => asked.length === 2)
  expect(asked[1]).toEqual(['join', '', 'vivianne://join?x'])
  screen.unmount()
}, 120_000)

test('opened by an invitation link, the page starts with it pasted and says who invites', async () => {
  const { calls } = standIn(unpaired)
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} link="vivianne://join?v=1" />)
  await screen.shows('Ana invites you to site')
  screen.unmount()
}, 120_000)

test('without a connection to the network there is nothing to invite with yet', async () => {
  const { calls } = standIn({ ...unpaired, myCode: null })
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} />)
  await screen.shows('Starting multiplayer… it needs a network connection.')
  expect(await screen.there('mp-invite')).toBe(false)
  screen.unmount()
}, 120_000)

const paired: Pairing = { ...unpaired, members: [{ name: 'You', you: true, presence: 'online', detail: 'Online' }, { name: 'Alex', you: false, presence: 'offline', detail: 'Offline · last synced 10:02' }], paired: true, myCode: null, status: 'Connected to Alex', tone: 'good', connected: true }

test('once paired, the members say who is here now', async () => {
  const { calls } = standIn(paired)
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} />)
  await screen.shows('Members · 1 of 2 online')
  for (const words of ['You', 'Alex', 'Offline · last synced 10:02']) expect(screen.said()).toContain(words)
  screen.unmount()
}, 120_000)

test('once paired: the talk and what the agents did side by side, Enter says a line, notes can be dismissed', async () => {
  const { calls, asked } = standIn({
    ...paired,
    notes: ['Both changed lib.rs'],
    chat: [{ who: 'Alex', text: 'pushed the parser' }],
    activity: Array.from({ length: 41 }, (_, at) => `You did thing ${at};`),
    lastSync: 'Synced a minute ago',
  })
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} />, 1100, 1600)
  await screen.shows('What the agents did')
  const said = screen.said()
  for (const words of ['Connected to Alex', 'Disconnect', 'Both changed lib.rs', 'Dismiss', 'Talk', 'Alex', 'pushed the parser', 'Synced a minute ago', "Partner's usage: not reported yet", 'You did thing 0;', 'You did thing 39;'])
    expect(said).toContain(words)
  // Newest first, and only the last forty.
  expect(said).not.toContain('You did thing 40;')

  await screen.type('pair-say', 'h i')
  screen.renderer.simulateKeystrokes('enter')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['send', 'hi'])
  // The box is emptied, so Enter again says nothing.
  screen.renderer.simulateKeystrokes('enter')
  await screen.press('pair-disconnect')
  await screen.until(() => asked.length === 2)
  await screen.press('dismiss-notes')
  await screen.until(() => asked.length === 3)
  expect(asked.slice(1)).toEqual([['disconnect'], ['dismissNotes']])
  expect(said).not.toContain('Allow and merge')
  screen.unmount()
}, 120_000)

test("a partner's changes to files that run code wait until they are allowed", async () => {
  const { calls, asked } = standIn({ ...paired, notes: ["Your partner's latest changes touch files that run code (build.rs), so they were not merged."], heldMerge: true })
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} />, 1100, 1600)
  await screen.shows('Allow and merge')
  await screen.press('allow-merge')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['allowMerge'])
  screen.unmount()
}, 120_000)

test('paired but not connected: it can be connected, and with nothing done yet the page says what will show', async () => {
  const { calls, asked } = standIn({ ...paired, status: 'Not connected', tone: 'idle', connected: false, problem: "Multiplayer isn't running: it needs a network connection." })
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} />)
  await screen.shows('Nothing yet. Each finished run shows up here, for both of you.')
  expect(screen.said()).toContain("Multiplayer isn't running: it needs a network connection.")
  await screen.press('pair-connect')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['connect'])
  screen.unmount()
}, 120_000)

test('signed in, the page lists friends with requests and your projects, and asks by handle', async () => {
  const { calls } = standIn(unpaired)
  const sent: unknown[] = []
  const crowd = { signedIn: true, handle: 'ada', projects: [{ id: 'p1', name: 'Site', summary: '', role: 'owner', owner: true, online: [{ name: 'Bob', working: true }] }, { id: 'p2', name: 'Engine', summary: 'Fast', role: 'contributor', owner: false, online: [] }],
    friends: { handle: 'ada', friends: [{ handle: 'bobby', name: null, avatar: null, since: 1 }], asked_me: [{ handle: 'cy', name: 'Cy', avatar: null, since: 1 }], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }
  const people = { crowd: () => crowd, run: async (c: unknown) => void sent.push(c) }
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} people={people} />)
  await screen.shows('@bobby')
  for (const words of ['Friends · 1', 'Wants to be friends', 'Your projects · 2', 'Site', 'Owner', 'Contributor', 'Bob is working', 'This folder']) expect(screen.said()).toContain(words)
  await screen.press('friend-accept-cy')
  await screen.until(() => sent.some(c => JSON.stringify(c).includes('acceptFriend')))
  await screen.type('friend-handle', 'd a n')
  await screen.press('friend-ask')
  await screen.until(() => sent.some(c => JSON.stringify(c).includes('"askFriend","handle":"dan"')))
})

test('an older service without friends says so instead of failing', async () => {
  const { calls } = standIn(unpaired)
  const crowd = { signedIn: true, handle: null, projects: [], friends: { handle: null, friends: [], asked_me: [], i_asked: [] }, friendsMissing: true, onlineMissing: false, problem: null }
  const screen = await mount(<Pair calls={calls} watch={() => {}} copy={async () => {}} onBack={() => {}} people={{ crowd: () => crowd, run: async () => {} }} />)
  await screen.shows("Friends aren't available on this service yet.")
})
