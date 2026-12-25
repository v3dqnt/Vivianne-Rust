// A complete micro-app: pairs with Vivianne, offers one tool, answers calls.
// Run: node docs/micro-apps/example-app.mjs   (Node 22+, no dependencies)
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const home = process.env.VIV_HOME ?? join(homedir(), '.viv')
const { url } = JSON.parse(readFileSync(join(home, 'apps', 'endpoint.json'), 'utf8'))
const tokenFile = join(home, 'apps', 'example-app.token')
const token = existsSync(tokenFile) ? readFileSync(tokenFile, 'utf8').trim() : undefined

const ws = new WebSocket(url)
let next = 1
const send = (method, params) => ws.send(JSON.stringify({ jsonrpc: '2.0', id: next++, method, params }))

ws.onopen = () =>
  send('hello', {
    api_version: 1,
    token,
    manifest: { id: 'example-app', name: 'Example app', version: '0.1.0', capabilities: ['tools'] },
  })

ws.onmessage = ({ data }) => {
  const m = JSON.parse(data)
  if (m.method === 'tool.call') {
    const text = String(m.params.arguments.text ?? '')
    const words = text.split(/\s+/).filter(Boolean).length
    ws.send(JSON.stringify({ jsonrpc: '2.0', id: m.id, result: { text: String(words) } }))
    return
  }
  if (m.error) return console.error('error', m.error.code, m.error.message)
  const r = m.result
  if (r?.token) writeFileSync(tokenFile, r.token) // returned once, keep it
  if (r?.status === 'pending')
    console.log(`Pending. Run: viv apps approve example-app --project <folder> --code ${r.pairing_code}`)
  if (r?.status === 'approved' && m.id === 1)
    send('tools.register', {
      tools: [
        {
          name: 'word_count',
          description: 'Count the words in a text.',
          input_schema: { type: 'object', properties: { text: { type: 'string' } }, required: ['text'] },
        },
      ],
    })
  if (r?.registered) console.log('Tool registered; waiting for calls.')
}
ws.onclose = () => console.log('Closed (switched off, or Vivianne stopped).')
