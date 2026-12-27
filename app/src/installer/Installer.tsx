// The installer's pages: a welcome, the options, the work, and the end. The same pages remove Vivianne again.
import { useState } from 'react'
import { DragArea, TrafficLights, framed } from '../ui/frame'
import { Field } from '../ui/field'
import { PressButton } from '../ui/button'
import { Switch } from '../ui/controls'
import { Shards, type ShardState } from '../ui/shards'
import { Text } from '../ui/text'
import { useLook } from '../ui/theme'
import { defaultDir, inUse, install, sizeOf, type Options, type Progress } from './steps'

export type Mode = 'install' | 'remove'
type Page = 'welcome' | 'options' | 'working' | 'done' | 'busy' | 'failed'

export interface Setup {
  mode: Mode
  version: string
  payload: Uint8Array
  /** This program's own file, kept beside the app so that it can remove it. */
  self: string
  /** Where Vivianne is now, when it is. */
  found: string | null
  /** For the done page: starts the app. */
  open: (dir: string) => void
  /** Takes Vivianne off; `settings` is true only when the person asked for that. */
  uninstall: (dir: string, settings: boolean, report: (progress: Progress) => void) => Promise<void>
  close: () => void
}

const megabytes = (bytes: number) => `${Math.round(bytes / 1024 / 1024)} MB`

function Bar({ fraction }: { fraction: number }) {
  const { colors } = useLook()
  return (
    <div testId="progress" style={{ display: 'flex', width: '100%', height: 4, borderRadius: 2, backgroundColor: colors.surface3 }}>
      <div style={{ display: 'flex', width: `${Math.round(Math.min(1, Math.max(0, fraction)) * 100)}%`, height: 4, borderRadius: 2, backgroundColor: colors.accent }} />
    </div>
  )
}

function Line({ label, hint, children }: { label: string; hint: string; children: React.ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <Text>{label}</Text>
        <Text size="xs" tone="subtle">{hint}</Text>
      </div>
      {children}
    </div>
  )
}

export function Installer({ setup }: { setup: Setup }) {
  const { colors } = useLook()
  const removing = setup.mode === 'remove'
  const [page, setPage] = useState<Page>('welcome')
  const [options, setOptions] = useState<Options>({ dir: setup.found ?? defaultDir(), desktop: false, path: true })
  // Deleting is asked for, never the default.
  const [alsoDelete, setAlsoDelete] = useState(false)
  const [progress, setProgress] = useState<Progress>({ label: '', fraction: 0 })
  const [problem, setProblem] = useState('')
  const [blocker, setBlocker] = useState('')
  const size = sizeOf(setup.payload)

  const run = async () => {
    const blocked = inUse(options.dir)
    if (blocked) {
      setBlocker(blocked)
      setPage('busy')
      return
    }
    setProgress({ label: '', fraction: 0 })
    setPage('working')
    // One turn so that the page is drawn before the work starts.
    await new Promise(resolve => setTimeout(resolve, 60))
    try {
      if (removing) await setup.uninstall(options.dir, alsoDelete, setProgress)
      else await install(setup.payload, setup.version, options, setProgress, setup.self)
      setPage('done')
    } catch (error) {
      setProblem(String((error as Error)?.message ?? error))
      setPage('failed')
    }
  }

  const mark: ShardState = page === 'working' ? 'running' : page === 'done' ? 'writing' : page === 'failed' || page === 'busy' ? 'waiting' : 'thinking'
  const name = removing ? 'Remove Vivianne' : setup.found ? 'Update Vivianne' : 'Welcome to Vivianne'

  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minWidth: 0, minHeight: 0 }}>
      <div testId="art" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', gap: 18, width: 270, flexShrink: 0, backgroundColor: colors.sidebar }}>
        <Shards state={mark} look="chrome" size={132} testId="mark" />
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 2 }}>
          <Text size="lg" weight={600}>Vivianne</Text>
          <Text size="xs" tone="subtle" second>{`Version ${setup.version}`}</Text>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', height: 40, flexShrink: 0, paddingRight: 8 }}>
          {framed ? <DragArea /> : <div style={{ display: 'flex', flexGrow: 1 }} />}
          {framed && <TrafficLights />}
        </div>
        <div testId={`page-${page}`} style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0, gap: 18, paddingLeft: 40, paddingRight: 40, paddingBottom: 32 }}>
          {page === 'welcome' && (
            <>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 10 }}>
                <Text size="title" weight={600}>{name}</Text>
                <Text tone="muted">
                  {removing ? 'This takes Vivianne off your computer. Your settings and threads stay unless you choose to delete them.' : 'A coding agent that lives on your computer. This takes under a minute and needs no administrator.'}
                </Text>
                {removing && (
                  <Line label="Also delete my settings and threads" hint="Your keys and past work. This cannot be undone.">
                    <Switch on={alsoDelete} onChange={setAlsoDelete} label="Also delete my settings and threads" testId="delete-settings" />
                  </Line>
                )}
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <Text size="xs" tone="subtle">{removing ? options.dir : `${megabytes(size)} on your disk`}</Text>
                <div style={{ display: 'flex', flexGrow: 1 }} />
                {!removing && <PressButton testId="options" kind="quiet" onPress={() => setPage('options')}>Options</PressButton>}
                <PressButton testId="go" kind={removing ? 'danger' : 'primary'} onPress={() => void run()}>{removing ? 'Remove' : setup.found ? 'Update' : 'Install'}</PressButton>
              </div>
            </>
          )}
          {page === 'options' && (
            <>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 14 }}>
                <Text size="lg" weight={600}>Options</Text>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <Text size="xs" tone="subtle">Install folder</Text>
                  <Field testId="folder" label="Install folder" value={options.dir} onChange={dir => setOptions({ ...options, dir })} />
                </div>
                <Line label="Use viv in terminals" hint="Adds the command line to your PATH.">
                  <Switch on={options.path} onChange={path => setOptions({ ...options, path })} label="Use viv in terminals" testId="opt-path" />
                </Line>
                <Line label="Shortcut on the desktop" hint="The Start menu always gets one.">
                  <Switch on={options.desktop} onChange={desktop => setOptions({ ...options, desktop })} label="Shortcut on the desktop" testId="opt-desktop" />
                </Line>
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <PressButton testId="back" kind="quiet" onPress={() => setPage('welcome')}>Back</PressButton>
                <div style={{ display: 'flex', flexGrow: 1 }} />
                <PressButton testId="go" kind="primary" onPress={() => void run()}>{setup.found ? 'Update' : 'Install'}</PressButton>
              </div>
            </>
          )}
          {page === 'working' && (
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 14 }}>
              <Text size="lg" weight={600}>{removing ? 'Removing Vivianne' : setup.found ? 'Updating Vivianne' : 'Installing Vivianne'}</Text>
              <Bar fraction={progress.fraction} />
              <Text size="xs" tone="subtle" oneLine>{progress.label}</Text>
            </div>
          )}
          {page === 'done' && (
            <>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 10 }}>
                <Text size="title" weight={600}>{removing ? 'Vivianne is removed' : 'Vivianne is ready'}</Text>
                <Text tone="muted">{removing ? 'Thank you for trying it.' : options.path ? 'Open it from the Start menu, or type viv in a new terminal.' : 'Open it from the Start menu.'}</Text>
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <div style={{ display: 'flex', flexGrow: 1 }} />
                <PressButton testId="close" kind={removing ? 'primary' : 'quiet'} onPress={setup.close}>Close</PressButton>
                {!removing && <PressButton testId="open" kind="primary" onPress={() => setup.open(options.dir)}>Open Vivianne</PressButton>}
              </div>
            </>
          )}
          {page === 'busy' && (
            <>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 10 }}>
                <Text size="lg" weight={600}>Vivianne is open</Text>
                <Text tone="muted">{`Close Vivianne (and any terminal running viv), then try again. ${blocker} is in use.`}</Text>
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
                <div style={{ display: 'flex', flexGrow: 1 }} />
                <PressButton testId="cancel" kind="quiet" onPress={setup.close}>Cancel</PressButton>
                <PressButton testId="retry" kind="primary" onPress={() => void run()}>Try again</PressButton>
              </div>
            </>
          )}
          {page === 'failed' && (
            <>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, justifyContent: 'center', gap: 10 }}>
                <Text size="lg" weight={600}>That did not work</Text>
                <Text tone="danger">{problem}</Text>
              </div>
              <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
                <div style={{ display: 'flex', flexGrow: 1 }} />
                <PressButton testId="cancel" kind="quiet" onPress={setup.close}>Close</PressButton>
                <PressButton testId="retry" kind="primary" onPress={() => void run()}>Try again</PressButton>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  )
}
