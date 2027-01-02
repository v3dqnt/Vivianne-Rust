# bench

The speed check. A change that claims to make something faster shows this table before and after.

    bash bench/run.sh          # every timing, one after another
    bash bench/run.sh --full   # also 50,000 facts (about 40 s more)

It builds `viv` and the timings in release into `target/`, which can take over half an hour the first time; the
timings then take about 80 s. It needs `bash`, `cargo` and `git`; `rg`, if installed, is the floor for search.

This folder is its own workspace, so building, testing and CI at the repository root never compile it. `run.sh` copies
the root `Cargo.lock` here, so the versions are the ones the repository locks. For the same reason a
`[profile.release]` in the root `Cargo.toml` changes `viv` but not the timing programs; to try a profile on both, set
the `CARGO_PROFILE_RELEASE_*` variables.

Every file, thread and fact is made up by the code, in a temporary folder that is removed at the end. `VIV_HOME`, the
user folders and the temporary folder all point into it, sign-ins are offline and the proxy leads nowhere. Nothing
calls a model.

## Reading the table

- **now**: the median of this run. **middle half**: the first and third quartile of the samples.
- **baseline**: `baseline.json`, taken at commit 9dcbe4e on an i7-13620H with 16 GB and Windows 11. On other hardware,
  compare two runs of your own instead.
- **floor**: the same work done by the plainest program, measured in this run.
- **target**: from "Measured today" in `CHECKLIST.md`.
- `machine differs`: the floor itself is more than 2x away from the baseline's (a faster disk, a busy antivirus), so the
  row says nothing about the code. Rows that wait for the disk to flush are the usual case.
- `faster` or `slower` is only said when the medians differ by more than 30%. A row whose middle half is wider than 30%
  of its median is `too noisy`: close other programs and builds, and run again.

Timings are warm cache. Other builds, antivirus and battery saving change them a lot, so run on a quiet machine.

## Not measured

- The screens (frame times, including Explore): the frame test in `app/src/perf` needs `app/node_modules` and a release
  add-on, which this command does not download or build.
- Memory recall quality (`crates/memory/examples/quiz.rs`): an accuracy score, not a timing.
- True cold start, app start, first reply, end of a turn, typing in a long thread, model and network time.
- Checkpoints, the change recorder and edit history, memory capture, MCP, browser, computer use, language servers,
  debuggers and `code_search`. The turn timings run with none of these attached.
