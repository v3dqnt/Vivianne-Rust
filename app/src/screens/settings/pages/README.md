# app/src/screens/settings/pages

One file per settings page.

| File | Holds |
| --- | --- |
| `Account.tsx`, `Providers.tsx`, `Reliability.tsx` | you, providers, limits and file access |
| `Devices.tsx` | the phone and this computer: taking work from the phone, the same conversations on both, and every device signed in to the account |
| `FailureRules.tsx` | the fallback models and a rule for each kind of failure, on the Reliability page |
| `Connections.tsx`, `Web.tsx`, `Computer.tsx` | apps and MCP servers; the agent browser; computer use |
| `Advisors.tsx` | the advisor and the council: who may review, kept in settings.json |
| `Local.tsx`, `Upkeep.tsx` | local models; components and updates. Nothing is behind these yet |
| `Library.tsx` | skills (real: found, searched with the agent's ranking, grouped by category in `SkillList.tsx`, switched on and off); mods and the vault (nothing behind them yet) |
| `Memory.tsx` | what is remembered of the person and the project |
| `SourceControl.tsx`, `SourceTools.tsx`, `GithubAccount.tsx` | how commits and reviews are written; tools and Linear; the GitHub account signed in with a code |
| `Automations.tsx`, `Tasks.tsx`, `TaskBox.tsx` | automations and scheduled tasks |
| `Machines.tsx`, `Diagnostics.tsx` | saved machines (SSH-config hosts, guided check, rename, install viv); what is recorded and sent |
| `Appearance.tsx`, `Layout.tsx` | the look, the sidebar and shortcuts |
| `providers/` | the parts of the Providers page |
