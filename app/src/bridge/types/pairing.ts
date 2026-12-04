/** Working with a partner. What the partner wrote is plain text. */
export interface Pairing {
  paired: boolean
  myCode: string | null
  status: string
  tone: 'good' | 'busy' | 'bad' | 'idle'
  connected: boolean
  notes: string[]
  chat: { who: string; text: string }[]
  activity: string[]
  lastSync: string | null
  usage: string
  problem: string | null
}
