# ui-chat/src/cards

The cards a reply can hold, written by the model as fenced `context` and `recommendation` blocks (`parse.rs`) and drawn natively (`mod.rs`).

- `chart.rs`: a fenced `chart` block (bar, line or pie) checked and made plain text, and the guidance the model gets for the Visual replies setting.
- `chart_card.rs`: draws a chart card: title, picture, then every label with its value as text. Its tests are in `chart_card_tests.rs`.

Parsing lives in `vivianne-host` (`chat/`).
