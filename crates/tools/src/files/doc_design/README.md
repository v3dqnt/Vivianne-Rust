# doc_design

Parts of `doc_design.rs` split out to keep it under the 600-line limit.

- `content.rs`: the blocks a document is made of and how they are read.
- `html.rs`: turning blocks into HTML and CSS.
- `slides.rs`: slides and decks as HTML.
- `charts.rs`: charts as SVG.
- `browser.rs`: finding the system browser and printing or capturing pages with it.
