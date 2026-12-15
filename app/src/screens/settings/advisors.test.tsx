// Settings, Advisor & council: a council is built seat by seat and says what is missing until it has three.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

test('seats are added and removed, and a short council says why it is not in use', async () => {
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-adv-'))} api={backend} at="advisors" />, 1100, 1400)
  await screen.shows('Advisor')
  await screen.shows('No council. Add at least three members.')
  await backend.providers.addCouncilMember('acp', 'zz-one')
  await backend.providers.addCouncilMember('acp', 'zz-two')
  expect((await backend.providers.advisors()).problem).toContain('at least 3')
  await expect(backend.providers.addCouncilMember('acp', 'zz-one')).rejects.toBeDefined()
  await expect(backend.providers.setAdvisor('no-such-provider/some-model')).rejects.toBeDefined()
  await backend.providers.removeCouncilMember('acp', 'zz-one')
  await backend.providers.removeCouncilMember('acp', 'zz-two')
  expect((await backend.providers.advisors()).members).toEqual([])
  screen.unmount()
}, 60_000)
