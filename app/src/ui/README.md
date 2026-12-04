# app/src/ui

Controls and the look, shared by every screen. Colours come from Rust (`DESIGN.md`); screens pick none of their own.

| File | Holds |
| --- | --- |
| `theme.tsx` | the look, the ground a window is drawn on, and the corner radii |
| `text.tsx` | text in the type scale |
| `button.tsx` | icon buttons, buttons with words and list rows |
| `field.tsx`, `dialog.tsx` | a box to type in, and a box over the window |
| `patch.tsx` | a unified diff, with its text for a screen reader |
| `state.ts` | a screen's state outside React |
| `icon.tsx` | the icons, from `icons/` |
