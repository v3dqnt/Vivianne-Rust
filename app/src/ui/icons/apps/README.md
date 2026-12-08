# app/src/ui/icons/apps

The mark of every app in the connections catalog (`crates/tools/src/connections/catalog.rs`), named by the app's id.
`index.ts` lists them; `AppTile` in `../../brand.tsx` draws them.

- `*.svg`: one-colour marks, drawn on the brand colour `index.ts` gives. Most are [Simple Icons](https://simpleicons.org)
  16.40.0 (CC0) with its brand colours; `exa`, `fal`, `ideogram`, `lovable`, `midjourney`, `mslearn`, `pika`, `runway` and
  `tavily` are [LobeHub Icons](https://github.com/lobehub/lobe-icons) 1.107.0 (MIT).
- `*.png` and `*.jpg`: the app's own icon in its colours, from its website's icon (128 px where the site offers it).

The marks are the companies' trademarks, shown only to name their apps. An app added to the catalog without a file here
gets its first letter on a tile.
