// The look: colours, size and typefaces.
import type { Look } from './types/theme'
import { native } from './native'

export const theme = {
  look: (systemDark: boolean): Look => JSON.parse(native.themeLook(systemDark)),
  /** Register each before drawing. */
  fontFiles: (): Buffer[] => native.fontFiles(),
}
