// Pictures of the project screens over a stand-in, for design review. Skipped unless VIV_SHOTS names a folder to
// write them to; nothing here touches the service, the keychain or the browser.
import { expect, test } from 'bun:test'
import { join } from 'node:path'
import type { ExploreCommand, ExplorePage, ProjectPage, ProjectSection } from '../../bridge'
import { mount } from '../../ui/harness'
import { Explore, type ExploreCalls } from './Explore'

const out = process.env.VIV_SHOTS

const project = (section: ProjectSection, editing = false): ProjectPage => ({
  id: 'p1',
  name: 'Vivianne Harness',
  chips: [{ text: 'public', warning: false }, { text: 'app', warning: false }, { text: 'ai', warning: false }, { text: 'claude', warning: false }],
  tabs: [{ section: 'overview', label: 'Overview' }, { section: 'changelog', label: 'Changelog' }, { section: 'people', label: 'People' }, { section: 'settings', label: 'Settings' }],
  section,
  publish: null,
  ownership: null,
  membership: { said: 'A maintainer approves each request.', button: { label: 'Ask to join', action: { do: 'join', note: '' }, danger: false }, join: 'Ask to join', loading: false },
  repository: 'v3dqnt/Vivianne-Rust',
  linkHint: false,
  texts: [
    { title: 'Summary', text: 'The agent harness for code, math, and science.' },
    { title: 'About', text: 'One desktop app for your own agent, coding agents over ACP, and assistants that keep working. Any model, your keys.' },
  ],
  requests: null,
  people: null,
  activity: null,
  canEdit: true,
  canLink: true,
  settings: [],
  pagesOff: false,
  draft: editing ? { changes: 3, editing: true, stale: false } : null,
  review: editing ? null : { state: 'held', said: 'Waiting for a reviewer at 4f2a9c1, for what the check found.', note: '', findings: [{ severity: 'review', path: 'package.json', what: 'an install script that downloads and runs code' }] },
  showcase: {
    icon: null,
    screenshots: [],
    videos: [{ id: 'v1', url: 'https://www.youtube.com/watch?v=x', caption: 'A two-minute tour', site: 'www.youtube.com' }],
    contributors: [
      { login: 'v3dqnt', avatar: null, commits: 812, profile: 'https://github.com/v3dqnt' },
      { login: 'maya-k', avatar: null, commits: 64, profile: 'https://github.com/maya-k' },
      { login: 'ren', avatar: null, commits: 9, profile: 'https://github.com/ren' },
    ],
    changelog: [
      { id: null, version: 'v0.9.0', title: 'Multiplayer', day: '2026-12-09', notes: 'Invite links, shared projects and a live usage page.', link: 'https://github.com/v3dqnt/Vivianne-Rust/releases/tag/v0.9.0', fromGithub: true },
      { id: 'c1', version: 'v0.8.2', title: '', day: '2026-12-01', notes: 'Fixed the settings wipe on model pick.\nThe council no longer races.', link: null, fromGithub: false },
    ],
    canEdit: editing,
    roomForScreenshots: true,
    roomForVideos: true,
  },
})

function standIn(open: ProjectPage | null, form: ExplorePage['form'] = null, more: Partial<ExplorePage> = {}): ExploreCalls {
  const page: ExplorePage = {
    connected: true,
    address: 'https://www.ninesi.xyz/vivianne',
    defaultAddress: true,
    connecting: false,
    account: { user: 'user_1', shown: 'v3dqnt', signInHost: null, waiting: null },
    front: { tab: 'discover', search: '', category: '', categories: [], looking: false, listings: [], more: false, yours: [], requests: [] },
    open,
    form,
    problem: null,
    notice: null,
    queue: null,
    ...more,
  }
  return { page: () => page, question: () => null, crowd: () => ({ signedIn: false, handle: null, projects: [], friends: { handle: null, friends: [], asked_me: [], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }), run: async (_: ExploreCommand) => page }
}

const shoot = async (name: string, calls: ExploreCalls, light = false) => {
  const screen = await mount(<Explore calls={calls} browse={() => {}} />, 1100, 900, undefined, light ? { dark: false } : undefined)
  await screen.until(() => screen.said().length > 0)
  await Bun.sleep(300)
  screen.renderer.flush()
  screen.renderer.captureScreenshot?.(join(out!, `${name}.png`))
  screen.unmount()
}

test.skipIf(!out)('pictures of the project screens', async () => {
  await shoot('project-overview', standIn(project('overview')))
  await shoot('project-editing', standIn(project('overview', true)))
  await shoot('project-changelog', standIn(project('changelog')))
  await shoot('project-form', standIn(null, {
    editing: false, name: '', summary: '', description: '', guidance: '', tags: '', category: 'app', categories: ['app', 'library', 'tool'],
    joinPolicies: [{ policy: 'approval', label: 'Ask to join', said: 'A maintainer approves each request.' }], joinPolicy: 'approval', local: null,
  }))
  await shoot('project-from-folder', standIn(null, {
    editing: false, name: 'charts', summary: 'Draws charts from data', description: 'A small tool that turns CSV files into charts.\n\nRuns in the terminal.', guidance: '', tags: '', category: '', categories: ['app', 'library', 'tool'],
    joinPolicies: [{ policy: 'approval', label: 'Ask to join', said: 'A maintainer approves each request.' }], joinPolicy: 'approval',
    local: {
      folder: 'C:/work/charts', name: 'charts', summary: 'Draws charts from data', description: '', repository: 'acme/charts', sha: '4f2a9c1e0b', pushed: true, marker: null, problems: [],
      findings: [{ severity: 'review', path: 'scripts/fetch.js', what: 'a long packed line that runs what it decodes' }],
    },
  }))
  const queued = standIn(null, null, { queue: [{ id: 'p9', name: 'Lure', summary: 'get it at bit.ly', repository: 'acme/lure', sha: '9b1c22a0', findings: [{ severity: 'review', path: 'listing', what: 'a shortened link' }] }] })
  const front = queued.page()
  front.front.tab = 'review'
  await shoot('review-queue', queued)
  expect(true).toBe(true)
})
