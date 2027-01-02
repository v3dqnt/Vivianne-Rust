// What Settings shows of a skill.
export interface SkillRow {
  name: string
  description: string
  /** `own`, `project`, `claude`, or a plugin's name. */
  origin: string
  /** The agent may load it. */
  on: boolean
  /** False for a skill meant for people only. */
  model_invocable: boolean
  /** The group the skill is shown under. */
  category: string
}
