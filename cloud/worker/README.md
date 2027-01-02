# cloud/worker

What makes the machine a person's job runs on while none of their computers is on. The service (`cloud/hub/src/cloud.rs`)
makes a Vercel Sandbox for it, starts `viv work --cloud --setup` there, and deletes it when it has nothing to do.

`template.py` makes the snapshot those machines start from. It builds `viv` in a Vercel Sandbox from this public
repository, takes a snapshot of it that does not expire, and deletes it:

```sh
python cloud/worker/template.py <branch>
```

The branch must have `viv work --cloud --setup`; the script checks that before it takes a snapshot, and that `bwrap`
runs there. A session on Vercel's Hobby plan lasts 45 minutes at most, and the build has to fit in it.

It takes `HUB_SANDBOX_TOKEN`, `HUB_SANDBOX_TEAM` and `HUB_SANDBOX_PROJECT` from the environment, or asks, and at the end
prints what to put in `HUB_SANDBOX_SNAPSHOT`. Run it again after a change to `viv`, and delete the old snapshot in
Vercel.

Nothing secret is in the snapshot. A machine is told whose job it does, its token and that person's Sarvam key on its
standard input, and keeps the token in memory only. The key is a file on the machine that the agent there could read;
the sandbox keeps no copy of its disk when it ends.
