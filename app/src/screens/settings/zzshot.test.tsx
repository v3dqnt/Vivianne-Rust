// Temporary: a picture of the Providers page with every provider and three connected.
import { test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend, type SettingsBackend } from './backend'
import { Settings } from './Settings'

const ALL = [['anthropic', 'Anthropic'], ['openai', 'OpenAI'], ['google', 'Google'], ['groq', 'Groq'], ['xai', 'xAI'], ['deepseek', 'DeepSeek'], ['mistral', 'Mistral'], ['together', 'Together AI'], ['fireworks', 'Fireworks AI'], ['openrouter', 'OpenRouter'], ['cerebras', 'Cerebras'], ['nvidia-nim', 'NVIDIA NIM'], ['nebius', 'Nebius Token Factory'], ['huggingface', 'Hugging Face'], ['cloudflare-workers-ai', 'Cloudflare Workers AI']]
const ON = ['anthropic', 'openai', 'openrouter']

test('shot', async () => {
  const api: SettingsBackend = {
    ...backend,
    providers: {
      ...backend.providers,
      page: async () => ({ cloud: ALL.map(([id, name]) => ({ id: id!, name: name!, connected: ON.includes(id!), saved: id !== 'openai', sourceLabel: id === 'openai' ? 'From an environment variable' : 'Saved on this computer' })), custom: [] }),
      custom: async () => [],
      formats: () => [{ id: 'openai', label: 'OpenAI' }, { id: 'anthropic', label: 'Anthropic' }],
      routing: async () => ({ enabled: true, auto: false, slots: [{ id: 'title', label: 'Titles', value: 'openai/gpt-5-mini' }, { id: 'review', label: 'Reviews', value: null }] }),
    },
    codingAgents: { ...backend.codingAgents, list: async () => [{ id: 'claude-acp', name: 'Claude Code', description: '', launcher: 'x', available: true, ready: true, signedIn: true, status: 'Ready' }, { id: 'codex-acp', name: 'Codex', description: '', launcher: 'x', available: true, ready: false, signedIn: false, status: 'Not set up' }], progress: () => null },
  } as SettingsBackend
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-shot-'))} api={api} at="providers" />, 1536, 1600)
  await screen.until(() => !screen.said().includes('Reading…'))
  console.log('BOX', JSON.stringify(await screen.window.getByTestId('provider-groq').boundingBox?.()))
  await screen.press('provider-groq')
  await new Promise(r => setTimeout(r, 500)); screen.renderer.flush()
  console.log('KEY', await screen.there('key-groq'), screen.said().includes('Add your Groq key'), await screen.window.getByTestId('provider-groq').count())
  await screen.window.screenshot({ path: join(process.env.SHOTS!, 'providers-full.png') })
  screen.unmount()
}, 120_000)
