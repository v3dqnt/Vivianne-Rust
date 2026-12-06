// Sizes for the panes a window is made of.

/** A pane that takes the room left over. Give it to every container that grows and holds others: a size said outright
 * is laid out once, while "grow" alone is measured twice at every level it is nested, so a list four panes deep drew
 * twenty times slower than the same list at the top. `flexBasis` wins along the parent's direction, the percentage
 * across it, so one set serves a row and a column. */
export const fill = { flexGrow: 1, flexBasis: 0, width: '100%', height: '100%', minWidth: 0, minHeight: 0 } as const
