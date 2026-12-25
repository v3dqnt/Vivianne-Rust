# host/src/work

Jobs from the person's phone, done on this computer. The design is `docs/plans/phone-jobs.md`.

- `mod.rs`: the loop: says this computer is here, with its models, and takes the next job; the switch; sharing keys.
- `job.rs`: one job: checks the order, fetches its files, runs the chosen model, sends back what it finished.
- `telling.rs`: a run's events as the phone hears them, and the questions with their signed answers.
- `folder.rs`: the job's `in/` and `out/`.
- `secrets.rs`: the pairing code. `parcel.rs`: keys sealed for a cloud machine. `state.rs`: what is remembered.
- `tests.rs`: whole jobs against a service in memory.
