// The People search and a person's page over a stand-in service: nothing is sent anywhere.
import { expect, test } from 'bun:test'
import type { Directory, ExploreCommand, ExplorePage, Relation } from '../../bridge'
import { mount } from '../../ui/harness'
import { Explore, type ExploreCalls } from './Explore'

function standIn() {
  const sent: ExploreCommand[] = []
  const page: ExplorePage = {
    connected: true,
    address: 'https://hub.example.com',
    defaultAddress: true,
    connecting: false,
    account: { user: 'user_me', shown: 'Me', signInHost: null, waiting: null },
    front: { tab: 'discover', search: '', category: '', categories: [], looking: false, listings: [], more: false, yours: [], requests: [] },
    open: null,
    form: null,
    problem: null,
    notice: null,
  }
  let directory: Directory = { query: '', found: [], open: null, problem: null }
  let relation: Relation = 'none'
  const calls: ExploreCalls = {
    page: () => page,
    crowd: () => ({ signedIn: true, handle: 'me', projects: [{ id: 'm1', name: 'My project', summary: '', role: 'owner', owner: true, online: [] }], friends: { handle: 'me', friends: [{ handle: 'bo', name: 'Bo', avatar: null, since: 1 }], asked_me: [{ handle: 'cy', name: null, avatar: null, since: 2 }], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }),
    people: () => directory,
    question: () => null,
    run: async command => {
      sent.push(command)
      if (command.call === 'findPeople') directory = { ...directory, query: command.query, found: [{ handle: 'ann', name: 'Ann <b>Lee</b>', avatar: null }] }
      if (command.call === 'showPerson') directory = { ...directory, open: { handle: 'ann', name: 'Ann <b>Lee</b>', bio: 'Builds tools.', avatar: null, banner: null, relation, projects: [{ id: 'p9', name: 'Tiny tool', description: 'Does one thing', language: 'Rust' }] } }
      if (command.call === 'askFriend') {
        relation = 'you-asked'
        if (directory.open) directory = { ...directory, open: { ...directory.open, relation } }
      }
      if (command.call === 'closePerson') directory = { ...directory, open: null }
      return page
    },
  }
  return { calls, sent }
}

test('a person is found by username, their page shows projects, and a friend can be added', async () => {
  const { calls, sent } = standIn()
  const screen = await mount(<Explore calls={calls} browse={() => {}} />)
  await screen.press('kind-people')
  await screen.type('people-search', 'ann')
  await screen.press('people-search-keep')
  await screen.until(() => sent.some(c => c.call === 'findPeople'))
  expect(sent.find(c => c.call === 'findPeople')).toEqual({ call: 'findPeople', query: 'ann' })
  // What a stranger wrote is drawn as written, not as markup.
  await screen.shows('Ann <b>Lee</b>')

  await screen.press('person-ann')
  await screen.shows('Builds tools.')
  await screen.shows('Tiny tool')
  // Messaging waits for the inbox.
  await screen.shows('Messages are coming soon')

  await screen.press('add-friend')
  await screen.until(() => sent.some(c => c.call === 'askFriend'))
  expect(sent.at(-1)).toEqual({ call: 'askFriend', handle: 'ann' })
  await screen.shows('Request sent')
  screen.unmount()
}, 120_000)

test('your own page lists friends, requests and projects, and a request can be accepted', async () => {
  const { calls, sent } = standIn()
  const screen = await mount(<Explore calls={calls} browse={() => {}} />)
  await screen.press('kind-you')
  await screen.shows('My project')
  await screen.shows('Bo')
  await screen.press('accept-cy')
  await screen.until(() => sent.some(c => c.call === 'acceptFriend'))
  expect(sent.at(-1)).toEqual({ call: 'acceptFriend', handle: 'cy' })
  screen.unmount()
}, 120_000)
