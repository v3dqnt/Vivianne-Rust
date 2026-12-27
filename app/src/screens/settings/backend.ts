// Everything the settings pages ask of Rust, so a test can stand in for whichever part would reach the keychain, the
// network or another program.
import { agentBrowser, automations, characters, codingAgents, computerUse, connections, devices, diagnostics, explore, github, memory, openAddress, profile, providers, savedMachines, settings, skills, sourceControl, tasks, updates } from '../../bridge'

export const backend = { agentBrowser, automations, characters, codingAgents, computerUse, connections, devices, diagnostics, explore, github, memory, openAddress, profile, providers, savedMachines, settings, skills, sourceControl, tasks, updates }

export type SettingsBackend = typeof backend

export interface PageProps {
  api: SettingsBackend
  /** The folder the window works in. */
  folder: string
}
