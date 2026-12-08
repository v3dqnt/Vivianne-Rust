// A company's mark beside a name: its logo when the app has one, otherwise the name's first letter on a tile whose
// colour is chosen from the name, so the same name always looks the same.
import claude from './icons/brand-claude.svg' with { type: 'text' }
import copilot from './icons/brand-githubcopilot.svg' with { type: 'text' }
import gemini from './icons/brand-googlegemini.svg' with { type: 'text' }
import openai from './icons/brand-openai.svg' with { type: 'text' }
import anthropicMark from './icons/lobe-anthropic.svg' with { type: 'text' }
import openaiMark from './icons/lobe-openai.svg' with { type: 'text' }
import googleMark from './icons/lobe-google.svg' with { type: 'text' }
import groqMark from './icons/lobe-groq.svg' with { type: 'text' }
import xaiMark from './icons/lobe-xai.svg' with { type: 'text' }
import deepseekMark from './icons/lobe-deepseek.svg' with { type: 'text' }
import mistralMark from './icons/lobe-mistral.svg' with { type: 'text' }
import togetherMark from './icons/lobe-together.svg' with { type: 'text' }
import fireworksMark from './icons/lobe-fireworks.svg' with { type: 'text' }
import openrouterMark from './icons/lobe-openrouter.svg' with { type: 'text' }
import cerebrasMark from './icons/lobe-cerebras.svg' with { type: 'text' }
import nvidiaMark from './icons/lobe-nvidia.svg' with { type: 'text' }
import nebiusMark from './icons/lobe-nebius.svg' with { type: 'text' }
import huggingfaceMark from './icons/lobe-huggingface.svg' with { type: 'text' }
import cloudflareMark from './icons/lobe-cloudflare.svg' with { type: 'text' }
import { memo } from 'react'
import { APP_MARKS } from './icons/apps'
import { useLook } from './theme'

/** A mark's source with its `currentColor` made concrete, computed once per mark: rebuilding it on every render handed
 * the native side a new string to parse for every tile, on every draw. */
const drawn = new Map<string, string>()
const recoloured = (svg: string) => {
  let out = drawn.get(svg)
  if (out === undefined) {
    out = svg.replaceAll('currentColor', '#000')
    drawn.set(svg, out)
  }
  return out
}

const MARKS: Record<string, string> = {
  anthropic: claude, claude, 'claude-acp': claude, 'claude-code': claude,
  openai, codex: openai, 'codex-acp': openai,
  gemini, 'gemini-cli': gemini,
  'github-copilot': copilot, copilot, 'copilot-acp': copilot,
}

/** Each cloud provider's own mark, drawn in its brand's colours: `ink` on `ground`. */
export const PROVIDERS: Record<string, { mark: string; ground: string; ink: string }> = {
  anthropic: { mark: anthropicMark, ground: '#d97757', ink: '#faf9f5' },
  openai: { mark: openaiMark, ground: '#f4f4f4', ink: '#0d0d0d' },
  google: { mark: googleMark, ground: '#4285f4', ink: '#ffffff' },
  groq: { mark: groqMark, ground: '#f55036', ink: '#ffffff' },
  xai: { mark: xaiMark, ground: '#0b0b0b', ink: '#ffffff' },
  deepseek: { mark: deepseekMark, ground: '#4d6bfe', ink: '#ffffff' },
  mistral: { mark: mistralMark, ground: '#fa520f', ink: '#ffffff' },
  together: { mark: togetherMark, ground: '#0f6fff', ink: '#ffffff' },
  fireworks: { mark: fireworksMark, ground: '#5019c5', ink: '#ffffff' },
  openrouter: { mark: openrouterMark, ground: '#6467f2', ink: '#ffffff' },
  cerebras: { mark: cerebrasMark, ground: '#f15a29', ink: '#ffffff' },
  'nvidia-nim': { mark: nvidiaMark, ground: '#76b900', ink: '#ffffff' },
  nebius: { mark: nebiusMark, ground: '#e0ff4f', ink: '#052b42' },
  huggingface: { mark: huggingfaceMark, ground: '#ffd21e', ink: '#1f1f1f' },
  'cloudflare-workers-ai': { mark: cloudflareMark, ground: '#f38020', ink: '#ffffff' },
}

const TONES = ['#3b5b8a', '#5b4b8a', '#8a4b6b', '#8a5b3b', '#4b7a5b', '#3b7a82', '#7a6b3b', '#6b4b3b']

/** A colour chosen from a name, the same every time. */
export const tone = (name: string) => TONES[[...name].reduce((sum, letter) => (Math.imul(sum, 31) + letter.charCodeAt(0)) >>> 0, 0) % TONES.length]!

export function BrandTile({ id, name, size = 22 }: { id: string; name: string; size?: number }) {
  const { colors, scale } = useLook()
  const mark = MARKS[id.toLowerCase()]
  const side = size * scale
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: side, height: side, borderRadius: side * 0.26, backgroundColor: mark ? colors.surface2 : tone(name), pointerEvents: 'none' }}>
      {mark ? (
        <svg source={recoloured(mark)} style={{ width: side * 0.64, height: side * 0.64, color: colors.ink }} />
      ) : (
        <text style={{ color: '#ffffff', fontSize: side * 0.5, fontWeight: 500 }}>{(name[0] ?? '?').toUpperCase()}</text>
      )}
    </div>
  )
}

/** A cloud provider's mark on its brand's own colour; a provider without one gets its first letter on a tone of its name. */
function ProviderTileView({ id, name, size = 40 }: { id: string; name: string; size?: number }) {
  const { scale } = useLook()
  const brand = PROVIDERS[id]
  const side = size * scale
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: side, height: side, borderRadius: side * 0.22, backgroundColor: brand?.ground ?? tone(name), pointerEvents: 'none' }}>
      {brand ? (
        <svg source={recoloured(brand.mark)} style={{ width: side * 0.56, height: side * 0.56, color: brand.ink }} />
      ) : (
        <text style={{ color: '#ffffff', fontSize: side * 0.46, fontWeight: 500 }}>{(name[0] ?? '?').toUpperCase()}</text>
      )}
    </div>
  )
}
/** Memoized: a tile's props are plain values, so a page redraw (a press, a keystroke) does not redraw every mark on it. */
export const ProviderTile = memo(ProviderTileView)

/** Whether a colour is light enough that a mark on it is drawn dark. */
const light = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map(at => parseInt(hex.slice(at, at + 2), 16) / 255) as [number, number, number]
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.6
}

/** An app's mark: its own icon where there is one, else its one-colour mark on its brand colour, else its first letter.
 * A brand colour near black is lifted a little, so the tile still shows on a dark page. */
function AppTileView({ id, name, size = 40 }: { id: string; name: string; size?: number }) {
  const { colors, scale } = useLook()
  const app = APP_MARKS[id]
  const side = size * scale
  const round = side * 0.22
  if (app?.png) return <img src={app.png} objectFit="cover" style={{ width: side, height: side, flexShrink: 0, borderRadius: round }} />
  const ground = app?.ground ? (app.ground === '#000000' || app.ground === '#181717' ? '#262626' : app.ground) : app ? colors.surface3 : tone(name)
  const ink = app?.ground && light(app.ground) ? '#111111' : '#ffffff'
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: side, height: side, borderRadius: round, backgroundColor: ground }}>
      {app?.svg ? (
        <svg source={recoloured(app.svg)} style={{ width: side * 0.56, height: side * 0.56, color: app.ground ? ink : colors.ink }} />
      ) : (
        <text style={{ color: '#ffffff', fontSize: side * 0.46, fontWeight: 500 }}>{(name[0] ?? '?').toUpperCase()}</text>
      )}
    </div>
  )
}
/** Memoized, as ProviderTile is: the grid's cards redraw on each keystroke in the search, their marks need not. */
export const AppTile = memo(AppTileView)
