# Working motion: one language for "the agent is busy"

Audit of every mark that says a run is working, written against `9b7f8e2` (working tree, 18 Dec 2026). Nothing in `app/`
was changed by this audit. The plans below are written so any agent can carry them out; the numbers are copied from
the motion rules this app already uses (`app/src/screens/shell/motion.tsx`: `EASE_OUT [0.23, 1, 0.32, 1]`,
`EASE_DRAWER [0.32, 0.72, 0, 1]`).

## What was found

The app has six ways to say "working", each on its own clock, with no shared tempo:

| Mark | Where | Clock | Rhythm |
|---|---|---|---|
| Shards | `screens/chat/Working.tsx:38` (transcript foot) | own timer, 33 ms | 4.6 s breath, light running 2.2 per second |
| Spinner (8 steps) | `Tool.tsx:72`, `Cluster.tsx:44`, `PlanCard.tsx:55`, `Threads.tsx:81`, `Rail.tsx:48`, `Library.tsx:113` | own timer, 100 ms | 0.8 s a turn, in 45° steps |
| Pixel grid | `Thought.tsx:37` | own timer, 50 ms | 650 ms chevron wave |
| Breathing label | `Working.tsx:39`, `Thought.tsx:41` | own timer, 50 ms | 1.4 s |
| Running thread's line | `screens/shell/motion.tsx:88` | `setInterval` 1100 ms plus a tween | 2.2 s round trip, easeInOut |
| Metal drop | `ConsultButton.tsx` | own timer, 50 ms | 1.3 to 2.4 s waves |

The elapsed time in `Working.tsx` adds a seventh timer (`useSince`, 100 ms). Nothing is in phase with anything else.

## Findings

| # | Severity | Category | Where | Finding |
|---|---|---|---|---|
| 1 | HIGH | Cohesion | table above | Six marks, seven timers, no shared tempo. One run shows a pixel grid, shards, a spinner and a travelling line at once, each at its own speed. |
| 2 | HIGH | Cohesion, purpose | `Thought.tsx:37`, `Working.tsx:38` | While the model thinks, the live thought row shows a pixel grid and a breathing "Thinking", and the working line below it shows shards and a breathing "Thinking". The same state is said twice, in two dialects. |
| 3 | HIGH | Physicality | `ui/shards.tsx:74-80` | A change of state snaps. `facets()` runs the new state's `hold()` at times `t - i * 0.09`, never the old state, so the "ripple" in its comment only shifts time and blends nothing. `turn` is `t * 0.1` while thinking and `t * 0.3` while running, so after 30 s a switch turns the ring by about 6 radians in one frame. |
| 4 | HIGH | Purpose | `Working.tsx:25-30`, `:9-22` | The mark's state is read back out of the display words with `startsWith('Running')`. "Waiting" covers three different things: waiting for your approval (the run is blocked on you), waiting for the model, and trying again after a failed call. They look identical. |
| 5 | MEDIUM | Performance | `ui/shards.tsx:153`, `loader.tsx:31`, `Working.tsx:34` | Three timers (33, 50, 100 ms) each set state and re-render separately, and each shard frame builds three SVG strings with up to twelve gradients, 30 times a second, on a machine that scrolls at 144 Hz. |
| 6 | MEDIUM | Easing | `shell/motion.tsx:103-104` | The running thread's line ping-pongs with `easeInOut` over 1.1 s to a hard-coded `172` px that is `SIDEBAR_WIDTH` less margins, so it breaks if the width changes. A loop that reverses reads as scanning, not as working. |
| 7 | LOW | Easing | `shell/motion.tsx:130` | The finished flash fades with `easeIn` over 0.9 s. An exit should start fast: `EASE_OUT`. |

Cleared: reduced motion is handled in every mark (the shards hold one pose, the spinner and line stand still, the time
keeps running). Nothing animates a keyboard action.

## Missed opportunities

- **A run's end.** The shards vanish the moment `state.since` is null (`Chat.tsx:70`). The sidebar row flashes when work ends, but the mark the person is looking at just disappears. A 300 ms settle (the ring closes into the ball, one flare, gone) says "done"; a failure that lets the facets drift apart and dim says "failed".
- **The approval wait.** It is the one time the run needs the person, and the mark idles like any other wait. One slow pulse of the lit shard, once every 2 s, would say "your turn" without an alert.
- **Thread row to transcript.** A running thread is a 13 px spinner in the sidebar and a 20 px shard mark in the transcript. Opening it changes the picture. The same mark at two sizes would carry the eye across.
- **A tool finishing.** In `Tool.tsx:71-77` the spinner is swapped for the result icon with no transition. A 120 ms fade and a rise from `scale(0.9)` with `EASE_OUT` would stop it teleporting.

## The plans, in order

Do 001 first: the others lean on its clock.

### 001 One beat, one vocabulary (findings 1, 2, 5, 6)

**Goal.** Every working mark reads one clock and one tempo, and the transcript says each state once.

1. In `app/src/ui/loader.tsx` add `useBeat(): number`, milliseconds since the first mark mounted, backed by one module-level
   `setInterval` of 16 ms that every subscriber listens to (start it on the first subscriber, clear it on the last). It stays
   still under reduced motion unless `always`, like `useClock`. Keep `useClock` as a thin wrapper over it so callers outside
   this plan do not change: `useClock(every)` returns the beat floored to a multiple of `every`.
2. Set one tempo in `loader.tsx`: `export const BREATH = 2300` (milliseconds). Use it for `Breathing` (now 1400), the spinner
   turn (one revolution is `BREATH / 3`, in 16 steps instead of 8), and the shard thinking cycle (`4.6 * 1000` becomes `2 * BREATH`).
   Running and writing keep their own motion but their loop lengths are multiples of `BREATH / 2`.
3. In `Thought.tsx`, while `live`, show the static `asterisk` icon, not `PixelGrid`, and do not breathe the label: the
   working line below already says "Thinking". Delete `PixelGrid` and `CHEVRON` from `loader.tsx` once nothing imports it
   (`grep -rn PixelGrid app/src`), with its test.
4. In `shell/motion.tsx` replace the running thread's line with the shard mark. `Working({ color })` becomes
   `Working({ state })` rendering `<Shards size={14} state={state} />` placed where `Spinner` is now in `Threads.tsx:81`.
   Remove the `setInterval`, the `far` state and the `172` constant. `Rail.tsx:48` takes the same mark at 14 px.
5. `ThreadRow` has only `running: boolean`. Add `doing: ShardState | null` to `ThreadRow` in `bridge/types/app.ts` and fill it
   where `sidebar()` is built from the open thread's last items using the function planned in 003; a thread on disk is
   `null`. Until 003 lands, pass `'thinking'`.
6. Update `README.md` in `app/src/ui/` and `app/src/screens/shell/`, and the header comments of the files changed.

**Verify.** `bun scripts/test.ts` (never bare `bun test`). Add a test that mounts three marks and asserts one timer is
running (spy on `setInterval`). Look at the transcript and the sidebar with a running thread: one tempo, no double "Thinking".
Feel-check at 144 Hz in a release build (`cargo build --release -p vivianne-shell`), not debug.

### 002 States that blend (finding 3)

**Goal.** Changing state moves the shards from one pose to the next over 350 ms, with no jump.

1. In `ui/shards.tsx`, `Shards` keeps a ref `{ from: ShardState, to: ShardState, at: number }`. When the `state` prop
   changes, set `from` to the old `to`, `to` to the new one, and `at` to the current `t`.
2. Add `blend(a: Facet[], b: Facet[], w: number): Facet[]`, a per-facet linear mix of `x1, y1, x2, y2`, of `hot`, and of
   each coordinate of `points` (parse once into numbers; keep numbers in `Facet` and join to a string only in
   `shardLayer`). `flip` comes from `b`.
3. In `shardLayer(layer, state, t)` take `{ from, to, at }` instead of `state`. Compute
   `w = ease(clamp((t - at - i * 0.09) / 0.35, 0, 1))` per shard `i`, so the change still runs round the ring, and
   `facets(to, t)` mixed over `facets(from, t)` by `w`. When `t - at > 0.35 + 5 * 0.09` skip the old pose: only one
   `facets()` runs in the steady state.
4. Make `turn` continuous by construction: it is already a linear function of `t` in each state, so the mix is
   continuous in `w`; keep it, do not add a clamp. Under reduced motion nothing blends (`w = 1`).

**Verify.** Extend `shards.shots.test.tsx` (it already writes pictures when `VIV_SHOTS` is set) with a strip of frames at
`at`, `at + 0.12`, `at + 0.24`, `at + 0.4` for thinking to running, and look at it. Add a unit test: for every pair of
states, `blend` at `w = 0` equals `facets(from, t)` and at `w = 1` equals `facets(to, t)` within 1e-6, and the largest
coordinate change between two frames 33 ms apart across the switch is under 6 units on the 100 sheet.

### 003 States that tell the truth (finding 4, and two missed opportunities)

**Goal.** The mark's state comes from the run, not from the words; approval and retry look different; the end is shown.

1. In `Working.tsx` change `doing(items, retry)` to return `{ words, state }`, with `state` set where the words are chosen
   and `shape()` deleted. Map: approval unanswered `'asking'`; retry `'retrying'`; tool without output `'running'`; last
   item a thought `'thinking'`; last item assistant `'writing'`; otherwise `'waiting'`.
2. Add `'asking'` and `'retrying'` to `ShardState` and `SHARD_STATES` in `ui/shards.tsx`.
   - `asking`: the waiting pose (joined 0, size 0.62, drift 15) with one shard held lit and its flare pulsing
     `0.55 + 0.45 * (0.5 + 0.5 * Math.cos(t * TAU / 2))` every 2 s. No turning.
   - `retrying`: the thinking pose held at `joined 0.5`, and the lit shard stepping back one place every 0.4 s
     (`lead: -((t / 0.4) | 0) % COUNT`), so it visibly retries.
3. Add an `ending?: 'done' | 'failed'` prop. `done`: over 300 ms `joined` goes to 1 and `size` to 1.06 then 0, with all
   `hot` at 1 for the first 100 ms; `failed`: over 400 ms `drift` goes to 14 and the body opacity to 0.35. Hold the last
   pose, do not loop. In `Chat.tsx` keep the working row mounted for 400 ms after `state.since` becomes null (a
   `useEffect` timeout, cleared on unmount), passing the ending, then unmount. Nothing is held under reduced motion.
4. Add the two states and the endings to `shards.shots.test.tsx` so they are drawn with the others.

**Verify.** A test per state through `Working`: given the items that mean it, `testId="working-grid"` carries that
state (expose it as an `aria-description`). `bun scripts/test.ts`, then a release build and a real run that asks for an
approval, retries a failed call and finishes.

### 004 Smaller things (findings 6 and 7, and the tool icon)

If 001 is done the running line is gone and finding 6 with it. Otherwise: replace `easeInOut` with `'linear'`, loop one
direction (left to right, then jump back under a fade), and take the distance from `SIDEBAR_WIDTH - 76`. In either case
change `Finished` to `{ duration: 0.4, ease: EASE_OUT }` from `[0.23, 1, 0.32, 1]` (its flash starts at 0.28 opacity, so
a faster fade reads cleaner). For the tool icon swap add `<Appear as="tip" from={4}>` around the result icon in
`Tool.tsx:76` (120 ms, `EASE_OUT`).

## Not decided here

How far the endings should go (a single flare or the full settle) is a matter of feel that this audit cannot judge from
code: play 003 at 5 times slower and then at speed before keeping it. The sidebar's look is a separate question.
