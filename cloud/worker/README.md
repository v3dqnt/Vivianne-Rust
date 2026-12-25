# cloud/worker

What makes the machine a person's job runs on while none of their computers is on. The service (`cloud/hub/src/cloud.rs`)
rents it from Boat, starts `viv work --cloud --setup` on it, and gives it back when it has nothing to do.

`template.py` makes the snapshot those machines start from. It builds `viv` on a Boat machine from this public
repository, saves that machine under a name, and deletes it:

```sh
python cloud/worker/template.py <branch>
```

The branch must have `viv work --cloud --setup`; the script checks that before it saves anything.

It asks for the Boat key, and at the end prints the name to put in `HUB_BOAT_TEMPLATE`. Run it again after a change to
`viv`. Boat bills for the time the build ran, and for snapshots above the ones the plan includes.

Nothing secret is in the snapshot. A machine is told whose job it does, its token and that person's Sarvam key on its
standard input, and keeps the token in memory only. The key is a file on the machine that the agent there could read;
the disk is erased when the machine ends.
