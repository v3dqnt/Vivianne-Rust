// Shared projects drawn offscreen over a stand-in: the keychain, the service and the browser are never touched.
import { expect, test } from 'bun:test'
import type { ExploreCommand, ExplorePage } from '../../bridge'
import { mount } from '../../ui/harness'
import { Explore, type ExploreCalls } from './Explore'

function standIn() {
  const sent: ExploreCommand[] = []
  const page: ExplorePage = {
    connected: true,
    address: 'https://hub.example.com',
    defaultAddress: true,
    connecting: false,
    account: { user: null, shown: null, signInHost: 'accounts.example.com', waiting: null },
    front: { tab: 'discover', search: '', category: '', categories: ['tools'], looking: false, listings: [{ id: 'p1', name: 'A shared tool', summary: '<b>not markup</b>', chips: [] }], more: false, yours: [], requests: [] },
    open: null,
    form: null,
    problem: null,
    notice: null,
  }
  let now = page
  const calls: ExploreCalls = {
    page: () => now,
    crowd: () => ({ signedIn: false, handle: null, projects: [], friends: { handle: null, friends: [], asked_me: [], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }),
    people: () => ({ query: '', found: [], open: null, problem: null }),
    question: action => (action.do === 'publish' ? { title: 'Publish it?', detail: 'Others will see it.', yes: 'Publish' } : null),
    run: async command => {
      sent.push(command)
      if (command.call === 'beginSignIn') now = { ...now, account: { ...now.account, waiting: 'https://accounts.example.com/go' } }
      if (command.call === 'finishSignIn') return new Promise(() => {})
      if (command.call === 'show') {
        now = { ...now, open: { id: 'p1', name: 'A shared tool', chips: [], tabs: [{ section: 'overview', label: 'Overview' }], section: 'overview', publish: { what: 'Not public yet', button: { label: 'Publish', action: { do: 'publish' }, danger: false } }, ownership: null, membership: { said: 'You own this', button: null, join: null, loading: false }, repository: null, linkHint: false, texts: [], requests: null, people: null, activity: null, canEdit: true, canLink: false, settings: [] } }
      }
      return now
    },
  }
  return { calls, sent }
}

test('signing in opens the browser and waits, and publishing asks first', async () => {
  const { calls, sent } = standIn()
  const opened: string[] = []
  const screen = await mount(<Explore calls={calls} browse={address => void opened.push(address)} />)
  // A stranger's words are drawn as written.
  await screen.shows('<b>not markup</b>')

  await screen.press('sign-in')
  await screen.shows('Finish signing in in your browser at accounts.example.com.')
  expect(opened).toEqual(['https://accounts.example.com/go'])
  expect(sent.map(command => command.call)).toContain('finishSignIn')

  await screen.press('featured-p1')
  await screen.press('publish')
  await screen.shows('Others will see it.')
  expect(sent.some(command => command.call === 'act')).toBe(false)
  await screen.press('confirm-yes')
  await screen.until(() => sent.some(command => command.call === 'act'))
  expect(sent.at(-1)).toEqual({ call: 'act', action: { do: 'publish' }, confirmed: true })
  screen.unmount()
}, 120_000)
