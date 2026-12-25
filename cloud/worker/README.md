# cloud/worker

A container that runs `viv` with no window on a Linux machine.

**Not yet built or run.** No Linux build of this workspace has been tried.

From the repository root:

```sh
docker build -f cloud/worker/Dockerfile -t viv-worker .
docker run --rm -it -v viv-data:/data -e <PROVIDER_KEY> viv-worker "hello"
```

To do jobs from the phone while your computer is off:

1. On your computer: `viv work export-sign-in auth.json`. Put that file in the volume as `/data/agent/auth.json`
   (readable by user 10001 only), then delete the copy.
2. `docker run -d -v viv-data:/data viv-worker`, and read what it prints with `docker logs`.
3. On your computer: `viv work share-keys <what it printed>`. This sends your provider keys, sealed for that machine.

Commands are held to the job's folder with bubblewrap, which needs user namespaces: some hosts and Docker's default
seccomp profile refuse them. Without them every command is asked for on the phone. The sign-in lasts 30 days. The keys
and the pairing code are files in `/data` that the agent itself could read, so use a machine that only you use.

- State lives in `/data` (`VIV_HOME`). Keep it on a volume.
- Keys come from the environment (`docker run -e`). Never copy them into the image.
- The process runs as an unprivileged user.
