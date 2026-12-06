// Models run on this computer. Nothing fills these lists yet, as in the old app, so each says it has nothing.
import { useState } from 'react'
import { Field } from '../../../ui/field'
import { Text } from '../../../ui/text'
import { Group } from '../Group'

export function LocalPage() {
  const [wanted, setWanted] = useState('')
  return (
    <>
      <Group title="This computer" hint="Whether models can run here."><Text tone="muted">Hardware not checked yet.</Text></Group>
      <Group title="Servers" hint="Each one serves a downloaded model."><Text tone="muted">No servers set up.</Text></Group>
      <Group title="Get models" hint="Search Hugging Face for models in GGUF form.">
        <Field testId="hf-query" label="Search models" placeholder="Search models" value={wanted} onChange={setWanted} />
      </Group>
      <Group title="Ollama" hint="Models already installed in Ollama."><Text tone="muted">Ollama has no models, or isn't running.</Text></Group>
      <Group title="Image models" hint="Models that make images on this computer."><Text tone="muted">Each model is a large download.</Text></Group>
    </>
  )
}
