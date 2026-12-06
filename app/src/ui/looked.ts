// For tests: what is drawn, as a flat list, and which parts of it are edged with a line.
import type { createTestRoot } from '@gpuix/react/testing'

export interface Drawn {
  type?: string
  testId?: string
  style?: Record<string, unknown>
  text?: string
  children?: Drawn[]
}

type Renderer = ReturnType<typeof createTestRoot>['renderer']

const walk = (node: Drawn, above: Drawn[] = []): { node: Drawn; above: Drawn[] }[] => [{ node, above }, ...(node.children ?? []).flatMap(child => walk(child, [...above, node]))]

export function tree(renderer: Renderer) {
  renderer.flush()
  return walk(renderer.toJSON() as unknown as Drawn)
}

/** The nearest test id of everything with a border. */
export function edged(renderer: Renderer) {
  return tree(renderer)
    .filter(({ node }) => Object.entries(node.style ?? {}).some(([name, value]) => /^border(Top|Right|Bottom|Left)?Width$/.test(name) && Number(value) > 0))
    .map(({ node, above }) => node.testId ?? [...above].reverse().find(up => up.testId)?.testId ?? 'unnamed')
}
