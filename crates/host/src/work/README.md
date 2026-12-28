# host/src/work

Jobs from the person's phone, done on this computer. The design is `docs/plans/phone-jobs.md`.

- `mod.rs`: the loop: says this computer is here, with its models, and takes the next job; the switch; sharing keys.
- `job.rs`: one job: checks the order, fetches its files, runs the chosen model, sends back what it finished.
- `local.rs`: work the Superbot hands over on this computer: the same run with no service, in a thread marked with how it stands, and the news taken back to the conversation that asked.
- `telling.rs`: a run's events as the phone hears them, and the questions with their signed answers.
- `going.rs`: what a job goes on with: an earlier job's conversation, or one of the person's own on this computer. It also writes down a task for the Superbot as it starts, so this computer shows it while it runs.
- `pulse.rs`: the calls beside the work: still at it, and what is said.
- `wake.rs`: listens on the realtime channel for the signal that there is news, so the next call is made at once. Polling goes on without it.
- `folder.rs`: the job's `in/` and `out/`.
- `park.rs`: a job from a phone that has had no yes here: held until it is allowed, a day at most.
- `offer.rs`: the projects and thinking levels this computer offers, and a job that chose one. `judgement.rs`: what a run is told when it asks for a written answer.
- `find.rs`: which project and conversation an order belongs to when none was named. `find_cases.rs`: twenty requests to put to a real model, run by hand. `carry.rs`: a job's files, both ways.
- `secrets.rs`: whose word an order is, and where a key is kept. `keys.rs`: the Sarvam key, kept the same here and in the account. `parcel.rs`: keys sealed for a cloud machine. `state.rs`: what is remembered.
- `tests.rs`: whole jobs against a service in memory.
- `new_project.rs`: something new that fits no project: offered as a choice, and made beside the others when picked.
- `status.rs`: when the service last answered, and the job being done, for the pages that say.
