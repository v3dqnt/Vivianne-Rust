// Pictures of the shards, for design review. Skipped unless VIV_SHOTS names a folder to write them to.
import { test } from 'bun:test'
import { join } from 'node:path'
import { mount } from './harness'
import { SHARD_LOOKS, SHARD_STATES, Shards } from './shards'
import { Text } from './text'

const out = process.env.VIV_SHOTS

test.skipIf(!out)('pictures of the shards, each metal in each state, at chat size and large', async () => {
  for (const size of [16, 20, 84]) {
    const screen = await mount(
      <div style={{ display: 'flex', flexDirection: 'column', gap: size > 30 ? 14 : 8, padding: 20 }}>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 12, paddingLeft: 80 }}>
          {SHARD_STATES.map(state => <div key={state} style={{ display: 'flex', width: size + 20 }}><Text size="xs" tone="subtle">{state}</Text></div>)}
        </div>
        {SHARD_LOOKS.map(look => (
          <div key={look} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
            <div style={{ display: 'flex', width: 68 }}><Text size="sm">{look}</Text></div>
            {SHARD_STATES.map(state => <div key={state} style={{ display: 'flex', width: size + 20 }}><Shards state={state} look={look} size={size} /></div>)}
          </div>
        ))}
      </div>,
      640,
      size > 30 ? 520 : 260,
    )
    await Bun.sleep(900)
    screen.renderer.flush()
    screen.renderer.captureScreenshot?.(join(out!, `shards-${size}.png`))
    screen.unmount()
  }
}, 60_000)
