// Settings, Connections. Kept by hand beside `crates/host/src/settings/connections.rs`.

export interface ConnectionApp {
  id: string
  name: string
  category: string
  description: string
  domain: string
  auth: 'oauth' | 'open' | 'token' | 'native'
  fields: { key: string; label: string; secret: boolean; placeholder: string }[]
  help: string
  helpUrl: string
  connected: boolean
  account: string | null
}

export interface McpServer {
  name: string
  kind: string
  detail: string
  tools: number
}
