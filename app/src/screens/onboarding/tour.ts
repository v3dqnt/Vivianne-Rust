// The tour's two pages as regions of a small drawing: where each is (in a 600 by 280 sketch), what it is called and
// what it is for. One is lit at a time.
export interface Region {
  id: string
  title: string
  note: string
  /** Where it is in the sketch. */
  at: { left: number; top: number; width: number; height: number }
}

export const SKETCH = { width: 600, height: 280 }

export const PAGES: { id: 'reviews' | 'issues'; label: string; regions: Region[] }[] = [
  {
    id: 'reviews',
    label: 'Reviews',
    regions: [
      { id: 'list', title: 'Pull requests', note: 'Every open pull request of this project, with its checks. Pick one to read it.', at: { left: 8, top: 40, width: 170, height: 232 } },
      { id: 'diff', title: 'The change', note: 'The files and lines that changed. Click a line to comment; the agent can answer your comments.', at: { left: 186, top: 40, width: 260, height: 232 } },
      { id: 'checks', title: 'Checks and review', note: 'Whether the checks pass, and what the reviewers and the agent found.', at: { left: 454, top: 40, width: 138, height: 110 } },
      { id: 'merge', title: 'Merge', note: 'Merging asks first, and only appears once the checks allow it.', at: { left: 454, top: 158, width: 138, height: 114 } },
    ],
  },
  {
    id: 'issues',
    label: 'Issues',
    regions: [
      { id: 'filters', title: 'Filters', note: 'Narrow the list by state, label or who it is assigned to.', at: { left: 8, top: 40, width: 584, height: 36 } },
      { id: 'list', title: 'The issues', note: 'Open issues of the project. Pick one to read it and its comments.', at: { left: 8, top: 84, width: 270, height: 188 } },
      { id: 'detail', title: 'Hand it to the agent', note: 'Start a thread from an issue and the agent works on it with the issue as its brief.', at: { left: 286, top: 84, width: 306, height: 188 } },
    ],
  },
]
