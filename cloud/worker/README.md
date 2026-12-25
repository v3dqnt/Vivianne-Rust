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

## A machine of your own

`Dockerfile` puts `viv` with no window in a container. **The image has not been built.** The same `viv` was built and run
on Linux (Ubuntu) without a container.

1. From the repository root: `docker build -f cloud/worker/Dockerfile -t viv-worker .`
2. On your computer: `viv work export-sign-in auth.json`. Put that file in the volume as `/data/agent/auth.json`
   (readable by user 10001 only), then delete the copy.
3. `docker run -d -v viv-data:/data viv-worker`, and read what it prints with `docker logs`.
4. On your computer: `viv work share-keys <what it printed>`. This sends your provider keys, sealed for that machine.

Commands are held to the job's folder with bubblewrap, which needs user namespaces: some hosts and Docker's default
seccomp profile refuse them. Without them every command is asked for on the phone. The sign-in lasts 30 days. The keys
are files in `/data` that the agent itself could read, so use a machine that only you use. State lives in `/data`
(`VIV_HOME`): keep it on a volume, and never copy keys into the image.
