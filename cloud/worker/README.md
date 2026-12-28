# cloud/worker

What makes the machine a person's job runs on while none of their computers is on. The service (`cloud/hub/src/cloud.rs`)
makes a Vercel Sandbox for it, starts `viv work --cloud --setup` there, and deletes it when it has nothing to do.

`template.py` checks that a sandbox can confine the agent's commands, and makes the snapshot those machines start
from. The `viv` in it is built by CI (`.github/workflows/cloud-viv.yml` on the desktop line), as the artifact
`viv-linux-x86_64`.

1. In Vercel, make a project used for nothing else. Note its id, your team id, and make an access token.
2. Check the sandbox first (a few minutes, nothing is kept):

   ```sh
   python cloud/worker/template.py --check
   ```

3. Get the binary from a finished `cloud-viv` run:

   ```sh
   gh run list --repo v3dqnt/Vivianne-Rust --workflow cloud-viv.yml
   gh run download <run id> --repo v3dqnt/Vivianne-Rust --name viv-linux-x86_64 --dir viv-linux
   ```

4. Make the snapshot:

   ```sh
   python cloud/worker/template.py viv-linux/viv
   ```

5. Set `HUB_SANDBOX_TOKEN`, `HUB_SANDBOX_TEAM`, `HUB_SANDBOX_PROJECT` and `HUB_SANDBOX_SNAPSHOT` where the service
   runs, and `HUB_CLOUD_MINUTES=60/200` on Vercel's Hobby plan.

The script takes the first three from the environment, or asks; type the token at its hidden prompt, not into a file or
a chat. It starts a second machine from the snapshot and checks it again before it prints the id. Run it again after a
change to `viv`, and delete the old snapshot in Vercel.

Nothing secret is in the snapshot. A machine is told whose job it does, its token and that person's Sarvam key on its
standard input, and keeps the token in memory only. The key is a file on the machine that the agent there could read;
the sandbox keeps no copy of its disk when it ends.
