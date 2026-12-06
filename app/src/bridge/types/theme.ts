// Written by hand to match `vivianne-host` (`theme/mod.rs`). Change them together.

export interface Colors {
  canvas: string
  sidebar: string
  recess: string
  surface1: string
  surface2: string
  surface3: string
  hairline: string
  hairlineStrong: string
  ink: string
  inkMuted: string
  inkSubtle: string
  inkDisabled: string
  accent: string
  accentText: string
  onAccent: string
  primary: string
  primaryHover: string
  primaryPressed: string
  onPrimary: string
  success: string
  warning: string
  danger: string
  diffAdded: string
  diffRemoved: string
}

export interface Look {
  dark: boolean
  /** The interface size, as a share of the normal one. */
  scale: number
  density: 'comfortable' | 'compact'
  width: 'narrow' | 'normal' | 'wide'
  /** The family the app's text is set in. */
  font: string
  /** The system asks for things to hold still. */
  reducedMotion: boolean
  colors: Colors
}
