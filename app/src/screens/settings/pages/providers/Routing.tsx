// Which model answers which request: the flow of a request through the sorter to a model, the sorter's own setup
// (Laya to download, a Jev key), the person's own conditions, and the quick model for background work.
import { memo, useState } from 'react'
import { PressButton } from '../../../../ui/button'
import { Choice, Switch } from '../../../../ui/controls'
import { Field } from '../../../../ui/field'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Secret } from '../../../../ui/secret'
import { Text } from '../../../../ui/text'
import { radius, useLook } from '../../../../ui/theme'
import type { Effort, Routing as RoutingPage, Sorter, Sorters, TriedRequest } from '../../../../bridge/types/providers'
import { Picker } from '../../Picker'
import type { PageProps } from '../../backend'
import { Item, Section, TINT } from '../../List'
import { Flow, type Target } from './Flow'

const TIERS = ['easy', 'medium', 'hard'] as const
const TIER_NAMES = { easy: 'Easy', medium: 'Medium', hard: 'Hard' } as const

/** `provider/model-id` as a person reads it. */
const modelName = (value: string | null) => (value ? value.slice(value.indexOf('/') + 1) : null)

function targetsOf(routing: RoutingPage): Target[] {
  const off = !routing.auto
  const conditions = routing.conditions.map((c, i): Target => ({ key: `condition-${i}`, title: c.when, model: modelName(c.model), custom: true }))
  const tiers = TIERS.map((id): Target => ({ key: id, title: TIER_NAMES[id], model: off ? 'Off: by difficulty is off' : modelName(routing.slots.find(s => s.id === id)?.value ?? null), custom: false }))
  return [...conditions, ...tiers]
}

/** Why the chosen sorter will use the rules instead, if it will. */
function fallback(sorter: Sorter, sorters: Sorters | undefined): string | null {
  if (!sorters) return null
  if (sorter === 'laya' && !(sorters.laya.installed && sorters.laya.enabled)) return 'Not set up yet: the rules sort'
  if (sorter === 'jev' && !(sorters.jevSaved || sorters.jevElsewhere)) return 'No key yet: the rules sort'
  return null
}

/** Where a tried request went, by its place in the flow. */
function placeOf(tried: TriedRequest, routing: RoutingPage): number {
  if (tried.slot === 'custom') return tried.condition ?? 0
  return routing.conditions.length + TIERS.indexOf(tried.slot)
}

/** Picking a model for a tier, the quick model, or a condition being written. */
type Choosing = { slot: string; label: string } | { condition: true }

export const Routing = memo(function Routing({ api }: PageProps) {
  const of = useResource(() => api.providers.routing())
  const [installing, setInstalling] = useState(false)
  const sorters = useResource(() => api.providers.routingSorters(), '', installing ? 1500 : undefined)
  const [choosing, setChoosing] = useState<Choosing | null>(null)
  const [draft, setDraft] = useState<{ at: number | null; when: string; model: string | null; thinking: Effort | null } | null>(null)
  const [trial, setTrial] = useState('')
  const [tried, setTried] = useState<{ result: TriedRequest; run: number } | null>(null)
  const { colors } = useLook()
  // The download has finished, one way or the other: stop asking how it goes.
  if (installing && sorters.data && !sorters.data.laya.installing && sorters.data.laya.progress === null && (sorters.data.laya.installed || sorters.data.laya.failed)) setInstalling(false)

  const pickModel = async () => (await api.providers.routingModels()).map(one => {
    const [provider = '', ...id] = one.value.split('/')
    return { provider, id: id.join('/'), name: one.label.replace(' (' + provider + ')', '') }
  })

  return (
    <Read of={of}>
      {routing => {
        const targets = targetsOf(routing)
        const quick = routing.slots.find(s => s.id === 'quick')
        const laya = sorters.data?.laya
        const downloading = Boolean(laya?.installing) || installing
        const tryIt = async () => {
          const text = trial.trim()
          if (!text) return
          const result = await api.providers.tryRouting(text)
          setTried({ result, run: Date.now() })
        }
        const triedPlace = tried ? placeOf(tried.result, routing) : null
        return (
          <>
            <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 14, padding: 16, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
                  <Text size="base" weight={600}>Routing</Text>
                  <Text size="xs" tone="subtle">Each message goes to the model for what it asks. Only that message moves; your pick stays.</Text>
                </div>
                <Switch testId="routing-enabled" label="Routing" on={routing.enabled} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('enabled', on))} />
              </div>
              <Flow
                targets={targets}
                sorter={routing.sorter}
                sorterNote={fallback(routing.sorter, sorters.data)}
                running={routing.enabled}
                shown={tried && triedPlace !== null ? { at: triedPlace, run: tried.run } : null}
                onSorter={sorter => void of.run('Saving', () => api.providers.setRoutingSorter(sorter))}
                onTarget={target => {
                  if (target.custom) {
                    const at = targets.indexOf(target)
                    const c = routing.conditions[at]!
                    setDraft({ at, when: c.when, model: c.model, thinking: c.thinking })
                  } else setChoosing({ slot: target.key, label: target.title })
                }}
              />
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
                  <Field testId="routing-try" label="Try a request" placeholder="Try a request: fix the crash in src/sync.rs" value={trial} onChange={value => { setTrial(value); if (!value) setTried(null) }} onSubmit={() => void tryIt()} />
                </div>
                <PressButton testId="routing-try-go" onPress={() => void tryIt()}>Try</PressButton>
              </div>
              {tried && (
                <Text size="xs" tone="muted" testId="routing-tried">
                  {`${tried.result.slot === 'custom' ? `Meets “${routing.conditions[tried.result.condition ?? 0]?.when ?? ''}”` : TIER_NAMES[tried.result.slot]} → ${targets[triedPlace ?? 0]?.model ?? 'your own pick'} · decided by ${tried.result.by}`}
                </Text>
              )}
              <div style={{ height: 1, backgroundColor: colors.hairline }} />
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
                  <Text size="sm" weight={500}>By difficulty</Text>
                  <Text size="xs" tone="subtle">{routing.auto ? 'A message that meets none of your conditions goes to Easy, Medium or Hard' : 'Off: only your conditions move a message; the rest stay on your pick'}</Text>
                </div>
                <Switch testId="routing-auto" label="By difficulty" on={routing.auto} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('auto', on))} />
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
                  <Text size="sm" weight={500}>Automatic reasoning</Text>
                  <Text size="xs" tone="subtle">{routing.autoThinking ? 'Critical work (production, security, payments) thinks hard; prototyping and quick tries think little' : 'Off: each message keeps the thinking you set in the composer'}</Text>
                </div>
                <Switch testId="routing-thinking" label="Automatic reasoning" on={routing.autoThinking} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('thinking', on))} />
              </div>
              {quick && (
                <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
                  <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
                    <Text size="sm" weight={500}>Quick model</Text>
                    <Text size="xs" tone="subtle">{quick.value ? `${modelName(quick.value)}, for background work like titles and summaries` : 'For background work like titles and summaries; not set'}</Text>
                  </div>
                  {quick.value && <PressButton testId="unset-quick" kind="quiet" onPress={() => void of.run('Saving', () => api.providers.setRoutingModel('quick'))}>Clear</PressButton>}
                  <PressButton testId="slot-quick" onPress={() => setChoosing({ slot: 'quick', label: 'Quick model' })}>Choose</PressButton>
                </div>
              )}
            </div>

            {routing.sorter === 'rules' && (
              <Section title="Sorter" note="Rules">
                <Item icon="page" color={TINT.teal} title="Written rules" detail="Reads the words, how long it is, the files it names, code and error traces. Nothing leaves this machine." />
              </Section>
            )}
            {routing.sorter === 'laya' && (
              <Section title="Sorter" note="Laya, on this machine">
                <Item icon="bot" color={TINT.indigo} title="Laya" detail={downloading ? laya?.progress ?? 'Starting…' : laya?.installed ? (laya.running ? 'Installed and running' : 'Installed') : 'Needs Python 3.10 or newer; the download, with PyTorch, is about 2 GB'} end={
                  laya?.installed && !downloading
                    ? <Switch testId="laya-enabled" label="Laya" on={laya.enabled} onChange={on => void sorters.run('Saving', () => api.providers.setLayaEnabled(on))} />
                    : <PressButton testId="laya-install" kind="primary" onPress={() => { if (downloading) return; setInstalling(true); api.providers.installLaya(); void sorters.reload() }}>{downloading ? 'Downloading…' : 'Download'}</PressButton>
                } />
                {laya?.failed && !downloading && <Item icon="warning" color={TINT.red} title="The download failed" detail={laya.failed} />}
              </Section>
            )}
            {routing.sorter === 'jev' && (
              <Section title="Sorter" note="Jev, hosted">
                <Item icon="link" color={TINT.orange} title="Jev key" detail={sorters.data?.jevSaved ? 'Saved in the keychain' : sorters.data?.jevElsewhere ? 'Set by TYPESAFE_API_KEY' : 'Not set'} end={
                  <>
                    {sorters.data?.jevSaved && <PressButton testId="jev-remove" kind="quiet" onPress={() => void sorters.run('Removing', () => api.providers.setJevKey(''))}>Remove</PressButton>}
                    <Secret testId="jev-key" label="Jev key" action="Save" onKeep={key => sorters.run('Saving', () => api.providers.setJevKey(key))} />
                  </>
                } />
                <Item icon="info" color={TINT.grey} title="What is sent" detail="The text of each message is sent to Jev to be sorted. With no key, or when Jev fails, the rules sort." />
              </Section>
            )}

            <Section title="Your conditions" note="Tried first, in order">
              {routing.conditions.map((c, i) => (
                <Item key={i} icon="pencil" color={TINT.pink} title={c.when} detail={`${modelName(c.model) ?? ''}${c.thinking ? ` · thinking ${c.thinking}` : ''}`} end={
                  <>
                    <PressButton testId={`condition-edit-${i}`} kind="quiet" onPress={() => setDraft({ at: i, when: c.when, model: c.model, thinking: c.thinking })}>Edit</PressButton>
                    <PressButton testId={`condition-remove-${i}`} kind="quiet" onPress={() => void of.run('Removing', () => api.providers.removeRoutingCondition(i))}>Remove</PressButton>
                  </>
                } />
              ))}
              {draft ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12 }}>
                  <Field testId="condition-when" label="When a request is about" placeholder="When a request is about… (debugging, a stack trace, flaky tests)" value={draft.when} onChange={when => setDraft({ ...draft, when })} />
                  <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                    <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                      <Text size="xs" tone="subtle">{draft.model ? `Goes to ${modelName(draft.model)}` : 'Choose the model it goes to'}</Text>
                    </div>
                    <PressButton testId="condition-model" onPress={() => setChoosing({ condition: true })}>{draft.model ? 'Change model' : 'Choose model'}</PressButton>
                    <PressButton testId="condition-cancel" kind="quiet" onPress={() => setDraft(null)}>Cancel</PressButton>
                    <PressButton testId="condition-save" kind="primary" onPress={() => {
                      if (!draft.model || !draft.when.trim()) return
                      const { at, when, model, thinking } = draft
                      void of.run('Saving', () => api.providers.setRoutingCondition(at, when, model, thinking)).then(saved => { if (saved) setDraft(null) })
                    }}>Save</PressButton>
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                    <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                      <Text size="xs" tone="subtle">Thinking</Text>
                    </div>
                    <Choice testId="condition-thinking" value={draft.thinking ?? 'auto'} onPick={t => setDraft({ ...draft, thinking: t === 'auto' ? null : t })} options={[{ id: 'auto', label: 'Auto' }, { id: 'off', label: 'Off' }, { id: 'low', label: 'Low' }, { id: 'medium', label: 'Medium' }, { id: 'high', label: 'High' }] as const} />
                  </div>
                  <Text size="xs" tone="subtle">Separate phrases with commas or “or”. A request naming any of them, as whole words, goes to this model; with Laya or Jev as the sorter, they are asked too.</Text>
                </div>
              ) : (
                <Item icon="plus" color={TINT.grey} title="Add a condition" detail="Your own: name the kind of request and the model for it" end={
                  <PressButton testId="condition-add" onPress={() => setDraft({ at: null, when: '', model: null, thinking: null })}>Add</PressButton>
                } />
              )}
            </Section>


            {choosing && (
              <Picker
                title={'condition' in choosing ? 'Model for this condition' : `Model for ${choosing.label}`}
                load={pickModel}
                onClose={() => setChoosing(null)}
                onPick={(provider, id) => {
                  setChoosing(null)
                  if ('condition' in choosing) {
                    if (draft) setDraft({ ...draft, model: `${provider}/${id}` })
                  } else void of.run('Saving', () => api.providers.setRoutingModel(choosing.slot, `${provider}/${id}`))
                }}
              />
            )}
          </>
        )
      }}
    </Read>
  )
})
