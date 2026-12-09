/** The Usage page. It never carries an agent's account, email or plan. */

export interface UsageAsk {
  range: 'week' | 'month' | 'all'
  mode: 'daily' | 'weekly' | 'cumulative'
}

export interface UsageFigure {
  label: string
  value: string
}

export interface UsageTable {
  headers: string[]
  rows: string[][]
}

export interface AgentUsage {
  id: string
  name: string
  signIn: 'account' | 'api_key' | 'gateway' | 'external' | 'none' | null
  unreported: string | null
  reported: string | null
  spent: string
  limits: { name: string; share: number | null; state: string }[]
  /** Whether it did anything in the range. */
  used: boolean
  /** Why its limits couldn't be read live just now, when they couldn't. */
  liveProblem: string | null
  /** Its figures in the range: requests, tokens, cost. */
  figures: UsageFigure[]
  /** The models it ran, most processed first; `share` is 0 to 1 of its processed tokens. */
  models: { name: string; processed: string; cost: string; share: number }[]
}

export interface AxisMark {
  value: number
  label: string
}

/** One day of the graphs: its figures, and how each is said. */
export interface UsagePoint {
  label: string
  processed: number
  cached: number
  cost: number
  said: { processed: string; cached: string; cost: string }
}

/** One day of the year's heatmap. */
export interface UsageDay {
  date: string
  requests: number
  tokens: number
  /** What the current mode colours by. */
  value: number
  /** What it says under the pointer. */
  tip: string
}

export interface UsagePage {
  totals: UsageFigure[][]
  note: string
  agents: AgentUsage[]
  quiet: boolean
  points: UsagePoint[]
  /** The marks of the graphs' value axes, from the top down. */
  axes: { tokens: AxisMark[]; cost: AxisMark[] }
  models: UsageTable
  days: UsageTable
  year: {
    figures: UsageFigure[]
    days: UsageDay[]
    most: number
    months: { week: number; name: string }[]
  }
}
