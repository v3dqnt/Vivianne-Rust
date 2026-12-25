// Frames of the shards at work, for a video. Skipped unless VIV_FRAMES names a folder to write them to.
import { test } from 'bun:test'
import { join } from 'node:path'
import { mount } from './harness'
import { SHARD_STATES, Shards } from './shards'
import { Text } from './text'

const out = process.env.VIV_FRAMES

test.skipIf(!out)('frames of each state at large size and sidebar size', async () => {
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18, padding: 24 }}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 40 }}>
        {SHARD_STATES.map(state => (
          <div key={state} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 10, width: 150 }}>
            <Shards state={state} size={120} />
            <Text size="sm" tone="muted">{state}</Text>
          </div>
        ))}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 40, alignItems: 'center' }}>
        {SHARD_STATES.map(state => (
          <div key={state} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, width: 150 }}>
            <Shards state={state} size={16} />
            <Text size="xs" tone="subtle">sidebar size</Text>
          </div>
        ))}
      </div>
    </div>,
    720,
    300,
    undefined,
    { reducedMotion: false },
  )
  await Bun.sleep(300)
  const start = Date.now()
  for (let i = 0; i < 200; i++) {
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `f${String(i).padStart(3, '0')}.png`) })
    await Bun.sleep(8)
  }
  console.log('frames', 200, 'ms', Date.now() - start)
  screen.unmount()
}, 120_000)
