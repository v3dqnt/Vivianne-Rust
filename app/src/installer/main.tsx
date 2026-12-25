// Opens the installer's window. `launch.ts` calls this once the native files are unpacked, since the theme needs them.
import { render } from '@gpuix/react'
import { Surface, ThemeProvider } from '../ui/theme'
import { framed } from '../ui/frame'
import { Installer, type Setup } from './Installer'

export function open(setup: Setup) {
  render(
    <ThemeProvider>
      <Surface>
        <Installer setup={setup} />
      </Surface>
    </ThemeProvider>,
    { title: setup.mode === 'remove' ? 'Remove Vivianne' : 'Vivianne Setup', width: 780, height: 470, resizable: false, titlebarTransparent: framed },
  )
}
