/** Working with a partner. What the partner wrote is plain text. */
export interface Pairing {
  /** You first, then the partner once paired. */
  members: { name: string; you: boolean; presence: 'online' | 'connecting' | 'offline'; detail: string }[]
  paired: boolean
  myCode: string | null
  status: string
  tone: 'good' | 'busy' | 'bad' | 'idle'
  connected: boolean
  notes: string[]
  /** The partner's latest commits change files that run code, and wait to be allowed. */
  heldMerge: boolean
  chat: { who: string; text: string }[]
  activity: string[]
  lastSync: string | null
  usage: string
  problem: string | null
  /** Invitations waiting to be used. Never their secrets. */
  invites: { id: string; project: string; expires: number }[]
  /** The link just made, shown until it is used, revoked or the page is left. */
  link: string | null
  /** What an invitation calls this project: the folder's name. */
  project: string
}

/** What a pasted invitation link offers, to show before joining. */
export interface InviteOffer {
  code: string
  name: string
  project: string
  remote: string | null
}
