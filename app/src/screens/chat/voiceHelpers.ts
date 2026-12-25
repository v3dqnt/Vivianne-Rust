// The advisor and the council, as the live voice sets them. These are app-wide settings, not part of a thread, so they
// go through the settings bridge, and each answer says what the page shows afterwards, not what was asked for.
import { settings, skills, type AdvisorsPage } from '../../bridge'
import type { Helpers } from './voiceTools'

const norm = (text: string) => text.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim()

/** The one entry whose label or value holds every word said; `null` when none or several do. */
export function pick<T>(entries: T[], said: string, name: (entry: T) => string): T | null {
  const words = norm(said).split(' ').filter(Boolean)
  if (!words.length) return null
  const exact = entries.filter(entry => norm(name(entry)) === norm(said))
  if (exact.length === 1) return exact[0]!
  const hits = entries.filter(entry => words.every(word => norm(name(entry)).includes(word)))
  return hits.length === 1 ? hits[0]! : null
}

const describe = (page: AdvisorsPage) =>
  `Advisor: ${page.advisors.find(a => a.value === page.advisor)?.label ?? 'none'}. Council (${page.members.length}): ${page.members.map(m => m.name).join(', ') || 'empty'}.${page.problem ? ` Not in use: ${page.problem}` : ''}`

export const helpers: Helpers = {
  async findSkills(query) {
    return skills.search(query).slice(0, 8).map(row => ({ name: row.name, category: row.category, description: row.description, on: row.on }))
  },
  async setAdvisor(name) {
    const page = await settings.advisors()
    if (name === null) {
      await settings.setAdvisor(null)
    } else {
      const found = pick(page.advisors, name, a => `${a.label} ${a.value}`)
      if (!found) return `Not changed: no single advisor matches "${name}". Advisors: ${page.advisors.map(a => a.label).slice(0, 12).join('; ')}.`
      if (!found.keyed) return `Not changed: ${found.label} has no key set up yet.`
      await settings.setAdvisor(found.value)
    }
    const after = await settings.advisors()
    return name === null ? (after.advisor === null ? `Changed. ${describe(after)}` : `Not changed. ${describe(after)}`) : after.advisor !== null ? `Changed. ${describe(after)}` : `Not changed. ${describe(after)}`
  },
  async changeCouncil(action, name) {
    const page = await settings.advisors()
    if (action === 'add') {
      const found = pick(page.advisors, name, a => `${a.label} ${a.value}`)
      if (!found) return `Not changed: no single model matches "${name}".`
      if (!found.keyed) return `Not changed: ${found.label} has no key set up yet.`
      await settings.addCouncilMember('api', found.value)
    } else {
      const found = pick(page.members, name, m => `${m.name} ${m.value}`)
      if (!found) return `Not changed: no single council member matches "${name}". Members: ${page.members.map(m => m.name).join('; ') || 'none'}.`
      await settings.removeCouncilMember(found.kind, found.value)
    }
    const after = await settings.advisors()
    const changed = after.members.length !== page.members.length
    return `${changed ? 'Changed.' : 'Not changed.'} ${describe(after)}`
  },
}
