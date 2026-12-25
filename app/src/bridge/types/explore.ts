/**
 * Shared projects. Everything a stranger wrote (names, summaries, notes) is plain text: draw it with no links or
 * pictures, and never put it in front of a model. The token goes in with `connect` and never comes back.
 */

export type ProjectRole = 'viewer' | 'contributor' | 'maintainer' | 'admin' | 'owner'
export type ProjectSection = 'overview' | 'changelog' | 'requests' | 'people' | 'settings' | 'activity'
export type JoinPolicy = 'open' | 'approval' | 'invite_only' | 'closed'
export type ProjectLifecycle = 'draft' | 'active' | 'archived' | 'suspended' | 'deletion_pending' | 'deleted'

export type ProjectAction =
  | { do: 'join'; note: string }
  | { do: 'withdraw'; request: string }
  | { do: 'accept'; project: string }
  | { do: 'decide'; request: string; revision: number; role: ProjectRole | null }
  | { do: 'giveRole'; user: string; role: ProjectRole }
  | { do: 'linkRepository'; text: string }
  | { do: 'unlinkRepository' }
  | { do: 'invite'; user: string }
  | { do: 'suspend' | 'reinstate' | 'remove' | 'block' | 'offerOwnership'; user: string }
  | { do: 'leave' | 'acceptOwnership' | 'publish' }
  | { do: 'setVisibility'; public: boolean }
  | { do: 'setLifecycle'; lifecycle: ProjectLifecycle }

export interface ProjectDraft {
  name: string
  summary: string
  description: string
  guidance: string
  tags: string
  category: string
  joinPolicy: JoinPolicy
  /** Picture files picked here, sent to the project's page once it is saved. */
  icon?: string | null
  screenshots?: string[]
}

/** One person on a friends list, by handle. */
export interface Friend { handle: string; name: string | null; avatar: string | null; since: number }
/** A shared project you belong to. */
/** Someone in one of your shared projects now. */
export interface Here { name: string; working: boolean }
export interface Joined { id: string; name: string; summary: string; role: string; owner: boolean; online: Here[] }
/** The Multiplayer page's people. `friendsMissing`: the service has no friends yet. */
export interface Crowd {
  signedIn: boolean
  handle: string | null
  projects: Joined[]
  friends: { handle: string | null; friends: Friend[]; asked_me: Friend[]; i_asked: Friend[] }
  friendsMissing: boolean
  /** The service does not say where presence is: who is online cannot be shown. */
  onlineMissing: boolean
  problem: string | null
}

/** One match in the people search. Pictures are public https addresses the host checked. */
export interface FoundPerson { handle: string; name: string | null; avatar: string | null }
export interface TheirProject { id: string; name: string; description: string; language: string | null }
export type Relation = 'me' | 'friend' | 'they-asked' | 'you-asked' | 'none'
export interface PersonPage {
  handle: string
  name: string | null
  bio: string
  avatar: string | null
  banner: string | null
  projects: TheirProject[]
  relation: Relation
}
export interface Directory { query: string; found: FoundPerson[]; open: PersonPage | null; problem: string | null }

export type ExploreCommand =
  | { call: 'crowd' }
  | { call: 'syncProjects' }
  | { call: 'findPeople'; query: string }
  | { call: 'showPerson'; handle: string }
  | { call: 'closePerson' }
  | { call: 'askFriend' | 'acceptFriend' | 'dropFriend'; handle: string }
  | { call: 'open' | 'connectIfSignedIn' | 'refresh' | 'more' | 'toggleConnecting' | 'back' | 'useDefault' }
  | { call: 'beginSignIn' | 'finishSignIn' | 'cancelSignIn' | 'signOut' | 'pushProfile' | 'newProject' | 'editProject' | 'cancelForm' }
  | { call: 'search'; text: string; category: string }
  | { call: 'front'; front: 'discover' | 'yours' | 'review' }
  | { call: 'show'; id: string }
  | { call: 'section'; section: ProjectSection }
  | { call: 'connect'; address: string; token: string }
  | { call: 'act'; action: ProjectAction; confirmed: boolean }
  | { call: 'submit'; draft: ProjectDraft }
  | { call: 'uploadMedia'; kind: 'icon' | 'screenshot'; path: string; caption?: string }
  | { call: 'addVideo'; url: string; caption?: string }
  | { call: 'removeMedia'; id: string }
  | { call: 'writeChange'; id?: string; version: string; releasedOn: string; notes: string }
  | { call: 'removeChange'; id: string }
  | { call: 'startEditing' }
  | { call: 'stopEditing' }
  | { call: 'discardDraft' }
  | { call: 'publishDraft' }
  | { call: 'prepareFolder'; path: string }
  | { call: 'decide'; id: string; approve: boolean; note?: string }

/** Something a check found: `block` is never listed, `review` waits for a reviewer. */
export interface Finding {
  severity: 'block' | 'review'
  path: string
  what: string
}

/** A folder on this computer, read before it is published. */
export interface ScannedFolder {
  folder: string
  name: string
  summary: string
  description: string
  repository: string | null
  sha: string | null
  pushed: boolean
  marker: string | null
  findings: Finding[]
  problems: string[]
}

export interface ShowcasePicture {
  id: string
  url: string
  caption: string
}

/** A project's icon, screenshots, videos, contributors and changelog, each checked before it is sent. */
export interface Showcase {
  icon: ShowcasePicture | null
  screenshots: ShowcasePicture[]
  videos: { id: string; url: string; caption: string; site: string }[]
  contributors: { login: string; avatar: string | null; commits: number; profile: string }[]
  changelog: { id: string | null; version: string; title: string; day: string; notes: string; link: string | null; fromGithub: boolean }[]
  canEdit: boolean
  roomForScreenshots: boolean
  roomForVideos: boolean
}

export interface ProjectQuestion {
  title: string
  detail: string
  yes: string
}

export interface ProjectChip {
  text: string
  warning: boolean
}

export interface ProjectButton {
  label: string
  action: ProjectAction
  danger: boolean
}

export interface ProjectSetting {
  what: string
  button: ProjectButton
}

export interface ProjectCard {
  id: string
  name: string
  summary: string
  chips: ProjectChip[]
}

export interface ProjectPage {
  id: string
  name: string
  chips: ProjectChip[]
  tabs: { section: ProjectSection; label: string }[]
  section: ProjectSection
  publish: ProjectSetting | null
  ownership: ProjectSetting | null
  membership: { said: string; button: ProjectButton | null; join: string | null; loading: boolean }
  repository: string | null
  linkHint: boolean
  texts: { title: string; text: string }[]
  requests: { who: string; note: string; approve: ProjectButton; decline: ProjectButton }[] | null
  people: {
    members: { user: string; who: string; chips: ProjectChip[]; menu: ProjectButton[] }[]
    leftOut: number
    canInvite: boolean
  } | null
  activity: { at: string; what: string; by: string }[] | null
  canEdit: boolean
  canLink: boolean
  settings: ProjectSetting[]
  showcase: Showcase | null
  /** The service keeps no pictures, videos or changelog yet. */
  pagesOff: boolean
  /** Changes kept on this computer, not yet published: only the person who made them sees them. */
  draft: { changes: number; editing: boolean; stale: boolean } | null
  /** The latest check before listing; only those who may publish see it. */
  review: { state: 'checked' | 'held' | 'approved' | 'refused'; said: string; findings: Finding[]; note: string } | null
}

export interface ExplorePage {
  connected: boolean
  address: string | null
  defaultAddress: boolean
  connecting: boolean
  account: { user: string | null; shown: string | null; signInHost: string | null; waiting: string | null }
  front: {
    tab: 'discover' | 'yours' | 'review'
    search: string
    category: string
    categories: string[]
    looking: boolean
    listings: ProjectCard[]
    more: boolean
    yours: { id: string; name: string; chips: ProjectChip[]; accept: ProjectButton | null }[]
    requests: { project: string | null; name: string; withdraw: ProjectButton }[]
  }
  open: ProjectPage | null
  form: {
    editing: boolean
    name: string
    summary: string
    description: string
    guidance: string
    tags: string
    category: string
    categories: string[]
    joinPolicies: { policy: JoinPolicy; label: string; said: string }[]
    joinPolicy: JoinPolicy
    local: ScannedFolder | null
  } | null
  problem: string | null
  notice: string | null
  /** The projects waiting for a reviewer; only a reviewer has it. */
  queue: { id: string; name: string; summary: string; repository: string | null; sha: string; findings: Finding[] }[] | null
}
