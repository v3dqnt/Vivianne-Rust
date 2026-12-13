// Settings, Machines: adding one checks the login first and says what to do, with the host's answers stood in for.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { MachineCheck, SavedMachine } from '../../bridge'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

function standIn(answers: MachineCheck[]) {
  const saved: SavedMachine[] = []
  const asked: unknown[][] = []
  const savedMachines = {
    ...backend.savedMachines,
    list: () => saved,
    addressProblem: () => null,
    add: (target: string, label = '') => void saved.push({ id: `m${saved.length}`, label, target, session: 'default', enabled: true, badge: '', status: 'Connected', summary: '', cached: false }),
    rename: (id: string, label: string) => void asked.push(['rename', id, label]),
    configHosts: () => [{ name: 'build', user: 'ci', hostname: '10.0.0.5' }, { name: 'gpu', user: null, hostname: null }],
    installPlan: async (target: string) => (asked.push(['plan', target]), { question: 'Install viv on box (linux x86_64) into ~/.local/bin/viv? [Y/n]', already: [], sha256: 'ab12cd34', source: 'release' }),
    install: async (target: string) => (asked.push(['install', target]), 'installed ~/.local/bin/viv'),
    check: async (target: string, trust = false) => (asked.push(['check', target, trust]), answers.shift()!),
  }
  return { saved, asked, api: { ...backend, savedMachines } }
}

const folder = () => mkdtempSync(join(tmpdir(), 'viv-machines-'))

test('a host from the SSH config is picked, its new key is shown and trusted, and then it is saved', async () => {
  const { saved, asked, api } = standIn([
    { step: 'newHostKey', fingerprints: ['256 SHA256:abc build (ED25519)'] },
    { step: 'ready', version: 'viv 0.4.1' },
  ])
  const screen = await mount(<Settings folder={folder()} api={api} at="machines" />, 1100, 900)
  await screen.press('ssh-host-build')
  await screen.press('machine-add')
  await screen.shows('SHA256:abc')
  expect(saved).toEqual([])
  await screen.press('machine-trust')
  await screen.until(() => saved.length === 1)
  expect(saved[0].target).toBe('build')
  expect(asked).toEqual([['check', 'build', false], ['check', 'build', true]])
  await screen.shows('viv 0.4.1')
  screen.unmount()
}, 120_000)

test('a refused sign-in says how to fix it and is saved only when asked; a changed key is never saved', async () => {
  const { saved, api } = standIn([{ step: 'signIn' }, { step: 'changedHostKey' }])
  const screen = await mount(<Settings folder={folder()} api={api} at="machines" />, 1100, 900)
  await screen.type('machine-target', 'm e @ b o x')
  await screen.press('machine-add')
  await screen.shows('ssh-copy-id')
  expect(saved).toEqual([])
  await screen.press('machine-add-anyway')
  await screen.until(() => saved.length === 1)

  await screen.type('machine-target', 'o t h e r')
  await screen.press('machine-add')
  await screen.shows('changed')
  expect(await screen.there('machine-add-anyway')).toBe(false)
  expect(await screen.there('machine-trust')).toBe(false)
  expect(saved.length).toBe(1)
  screen.unmount()
}, 120_000)

test('a saved machine is renamed', async () => {
  const { asked, api } = standIn([{ step: 'ready', version: 'viv 1' }])
  api.savedMachines.add('box', 'Box')
  const screen = await mount(<Settings folder={folder()} api={api} at="machines" />, 1100, 900)
  await screen.press('rename-machine-m0')
  await screen.until(async () => await screen.there('rename-machine-m0-name'))
  await screen.type('rename-machine-m0-name', 'b u i l d')
  await screen.shows('Boxbuild')
  await screen.press('rename-machine-m0-save')
  await screen.until(() => asked.some(call => call[0] === 'rename'))
  expect(asked.find(call => call[0] === 'rename')).toEqual(['rename', 'm0', 'Boxbuild'])
  screen.unmount()
}, 120_000)

test('viv is installed from the app only after the question is shown and a yes is pressed', async () => {
  const { asked, api } = standIn([{ step: 'noViv' }])
  const screen = await mount(<Settings folder={folder()} api={api} at="machines" />, 1100, 900)
  await screen.type('machine-target', 'b o x')
  await screen.press('machine-add')
  await screen.press('machine-install')
  await screen.shows('Install viv on box')
  await screen.shows('ab12cd34')
  expect(asked.some(call => call[0] === 'install')).toBe(false)
  await screen.press('machine-install-yes')
  await screen.shows('installed ~/.local/bin/viv')
  expect(asked.filter(call => call[0] === 'install')).toEqual([['install', 'box']])
  screen.unmount()
}, 120_000)
