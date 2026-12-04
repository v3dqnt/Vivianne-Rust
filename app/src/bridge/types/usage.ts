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
}

export interface UsagePage {
  totals: UsageFigure[][]
  note: string
  agents: AgentUsage[]
  quiet: boolean
  points: { label: string; processed: number; cached: number; cost: number }[]
  models: UsageTable
  days: UsageTable
  year: {
    figures: UsageFigure[]
    days: { date: string; requests: number; tokens: number; value: number }[]
    most: number
    months: { week: number; name: string }[]
  }
}
