// Undoing the newest run, or going back to a message: what would be put back, file by file, to look at and change
// before anything is written. A file can be left out, opened to see the change it would lose, and a rewind can leave
// the conversation alone and put only the files back. Nothing is written until the button is pressed.
import { useEffect, useState } from 'react'
import { Button } from '@gpuix/react'
import type { UndoFile, UndoPlan } from '../../bridge'
import { PressButton } from '../../ui/button'
import { CodeLines } from '../../ui/code'
import { Box, BoxButtons } from '../../ui/dialog'
import { Switch } from '../../ui/controls'
import { Icon } from '../../ui/icon'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'

const SHOWN_MESSAGES = 6

const ACTION: Record<UndoFile['action'], string> = { restore: 'Put back', remove: 'Delete', recreate: 'Make again' }

/** What putting the file back does, in a few words: delete a file of this many lines, or take it from N lines to M. */
function effect(file: UndoFile): string {
  const lines = (n: number) => `${n} ${n === 1 ? 'line' : 'lines'}`
  if (file.action === 'remove') return `Delete · ${lines(file.lines_now)}`
  if (file.action === 'recreate') return `Make again · ${lines(file.lines_back)}`
  return `${lines(file.lines_now)} → ${lines(file.lines_back)}`
}

function Row({ file, on, onChange, open, onOpen, diff }: { file: UndoFile; on: boolean; onChange: (on: boolean) => void; open: boolean; onOpen: () => void; diff: string | null }) {
  const { colors } = useLook()
  const blocked = file.blocked !== null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, minWidth: 0 }}>
        {blocked ? (
          <div style={{ display: 'flex', width: 36, flexShrink: 0, justifyContent: 'center' }}><Icon name="warning" color={colors.warning} size={14} /></div>
        ) : (
          <Switch testId={`undo-file-${file.path}`} label={`${ACTION[file.action]} ${file.path}`} on={on} onChange={onChange} />
        )}
        <Button testId={`undo-open-${file.path}`} aria-label={`Show the change to ${file.path}`} aria-expanded={open} onClick={onOpen} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexGrow: 1, flexBasis: 0, minWidth: 0, paddingTop: 3, paddingBottom: 3, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface2 } }}>
          <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={12} />
          <div style={{ display: 'flex', flexGrow: 1, flexBasis: 0, minWidth: 0 }}><Text mono oneLine tone={blocked ? 'subtle' : undefined}>{file.path}</Text></div>
          <Text size="xs" tone="subtle" oneLine>{blocked ? 'Cannot be put back' : effect(file)}</Text>
        </Button>
      </div>
      {blocked && <div style={{ display: 'flex', paddingLeft: 46 }}><Text size="xs" tone="muted">{file.blocked}</Text></div>}
      {open && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 46, minWidth: 0 }}>
          {diff === null ? <Text size="xs" tone="subtle">Reading…</Text> : <CodeLines code={diff} limit={20} />}
        </div>
      )}
    </div>
  )
}

export function UndoBox({ kind, store }: { kind: 'undo' | 'rewind'; store: ThreadStore }) {
  const run = kind === 'undo'
  const of = useResource(() => store.previewUndo())
  return (
    <Box testId="undo-box" width={560} title={run ? 'Undo the newest run' : 'Go back to before this message'} onClose={() => store.answerQuestion(false)}>
      {of.data ? <Plan plan={of.data} store={store} /> : of.problem ? <Failed why={of.problem} run={run} store={store} /> : <Text tone="subtle">Looking at what would change…</Text>}
    </Box>
  )
}

function Failed({ why, run, store }: { why: string; run: boolean; store: ThreadStore }) {
  return (
    <>
      <Text tone="muted">{why}</Text>
      <BoxButtons>
        <PressButton testId={run ? 'undo-no' : 'confirm-no'} onPress={() => store.answerQuestion(false)}>Cancel</PressButton>
        {run && <PressButton testId="undo-legacy" kind="danger" onPress={store.undoFromCheckpoints}>Undo from the saved checkpoints</PressButton>}
      </BoxButtons>
    </>
  )
}

function Plan({ plan, store }: { plan: UndoPlan; store: ThreadStore }) {
  const { colors } = useLook()
  const run = plan.kind === 'run'
  const doable = plan.files.filter(file => file.blocked === null)
  const [off, setOff] = useState<string[]>([])
  const [cut, setCut] = useState(true)
  const [open, setOpen] = useState<string | null>(null)
  const [diffs, setDiffs] = useState<Record<string, string>>({})
  const [allMessages, setAllMessages] = useState(false)
  const [sure, setSure] = useState(false)
  useEffect(() => {
    if (!open || diffs[open] !== undefined) return
    void store.undoDiff(open).then(
      text => setDiffs(held => ({ ...held, [open]: text })),
      error => setDiffs(held => ({ ...held, [open]: error instanceof Error ? error.message : String(error) })),
    )
  }, [open])
  const chosen = doable.filter(file => !off.includes(file.path)).map(file => file.path)
  const nothing = chosen.length === 0 && (run || !cut)
  const picked = doable.filter(file => chosen.includes(file.path))
  const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`
  const deletes = picked.filter(file => file.action === 'remove').length
  const makes = picked.filter(file => file.action === 'recreate').length
  const restores = picked.length - deletes - makes
  const doing = [deletes && `delete ${count(deletes, 'file')} the run created`, makes && `make ${count(makes, 'file')} again`, restores && `put back ${count(restores, 'file')}`, !run && cut && plan.cut.length > 0 && `remove ${count(plan.cut.length, 'message')} from the conversation`].filter(Boolean).join(', ')
  const messages = allMessages ? plan.cut : plan.cut.slice(0, SHOWN_MESSAGES)
  const label = run
    ? `Undo ${chosen.length} ${chosen.length === 1 ? 'file' : 'files'}`
    : cut ? (chosen.length ? `Go back and put back ${chosen.length} ${chosen.length === 1 ? 'file' : 'files'}` : 'Go back') : `Put back ${chosen.length} ${chosen.length === 1 ? 'file' : 'files'}`
  return (
    <>
      <Text tone="muted">
        {run
          ? 'Choose which files the run changed to put back. A file changed again since cannot be, and is left as it is.'
          : 'Choose what going back does. Nothing is written until you press the button, and the whole conversation is saved first.'}
      </Text>
      {!run && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 }}>
            <Switch testId="undo-cut" label="Cut the conversation" on={cut} onChange={setCut} />
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
              <Text>Cut the conversation back to this message</Text>
              <Text size="xs" tone="subtle">{cut ? `${plan.cut.length} ${plan.cut.length === 1 ? 'message goes' : 'messages go'}. This message goes back into the box.` : 'The conversation stays as it is.'}</Text>
            </div>
          </div>
          {cut && plan.cut.length > 0 && (
            <div testId="undo-messages" style={{ display: 'flex', flexDirection: 'column', gap: 2, paddingLeft: 46, minWidth: 0 }}>
              {messages.map((message, at) => (
                <div key={at} style={{ display: 'flex', flexDirection: 'row', gap: 8, minWidth: 0 }}>
                  <div style={{ display: 'flex', width: 38, flexShrink: 0 }}><Text size="xs" tone="subtle">{message.who === 'you' ? 'You' : 'Agent'}</Text></div>
                  <div style={{ display: 'flex', flexGrow: 1, flexBasis: 0, minWidth: 0 }}><Text size="xs" tone="muted" oneLine>{message.text || '…'}</Text></div>
                </div>
              ))}
              {plan.cut.length > SHOWN_MESSAGES && (
                <div style={{ display: 'flex', flexDirection: 'row' }}>
                  <PressButton testId="undo-more-messages" kind="quiet" onPress={() => setAllMessages(!allMessages)}>{allMessages ? 'Show fewer' : `Show all ${plan.cut.length}`}</PressButton>
                </div>
              )}
            </div>
          )}
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <div style={{ display: 'flex', flexGrow: 1 }}>
          <Text weight={600}>{plan.files.length === 0 ? 'No files to put back' : `Files · ${chosen.length} of ${plan.files.length} chosen`}</Text>
        </div>
        {doable.length > 0 && <PressButton testId="undo-all" kind="quiet" onPress={() => setOff([])}>All</PressButton>}
        {doable.length > 0 && <PressButton testId="undo-none" kind="quiet" onPress={() => setOff(doable.map(file => file.path))}>None</PressButton>}
      </div>
      {plan.files.length > 0 && (
        <div testId="undo-files" style={{ display: 'flex', flexDirection: 'column', gap: 6, maxHeight: 300, overflowY: 'scroll', paddingTop: 2, paddingBottom: 2, borderTopWidth: 1, borderTopColor: colors.hairline }}>
          {plan.files.map(file => (
            <Row
              key={file.path}
              file={file}
              on={!off.includes(file.path)}
              onChange={on => setOff(on ? off.filter(path => path !== file.path) : [...off, file.path])}
              open={open === file.path}
              onOpen={() => setOpen(open === file.path ? null : file.path)}
              diff={open === file.path ? diffs[file.path] ?? null : null}
            />
          ))}
        </div>
      )}
      {sure && (
        <div testId="undo-sure-text" style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <Text weight={600}>{`This will ${doing}.`}</Text>
          <Text size="xs" tone="muted">{run ? 'A file the run created is deleted for good. Nothing else in the project is touched.' : 'A copy of the whole conversation is saved first. A file this thread created is deleted for good.'}</Text>
        </div>
      )}
      <BoxButtons>
        {sure ? (
          <>
            <PressButton testId="undo-back" onPress={() => setSure(false)}>Back</PressButton>
            <PressButton testId="undo-sure" kind="danger" onPress={() => store.applyUndo(chosen, cut)}>Yes, do it</PressButton>
          </>
        ) : (
          <>
            <PressButton testId={run ? 'undo-no' : 'confirm-no'} onPress={() => store.answerQuestion(false)}>Cancel</PressButton>
            <PressButton testId={run ? 'undo-yes' : 'confirm-yes'} kind={nothing ? 'secondary' : 'danger'} onPress={() => (nothing ? undefined : setSure(true))}>{nothing ? 'Nothing chosen' : label}</PressButton>
          </>
        )}
      </BoxButtons>
    </>
  )
}
