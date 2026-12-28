"""Makes the Vercel Sandbox snapshot that the service starts cloud machines from (`HUB_SANDBOX_SNAPSHOT`): Vercel's
Ubuntu with `viv` in it, built there from the public repository. Run it again after a change to `viv`.

    python cloud/worker/template.py <branch>

It takes `HUB_SANDBOX_TOKEN` (a Vercel access token), `HUB_SANDBOX_TEAM` and `HUB_SANDBOX_PROJECT` from the
environment, or asks. It keeps the token nowhere. The build machine is deleted at the end. Vercel counts the time it
ran, and keeping the snapshot.
"""

import getpass
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ADDRESS = os.environ.get("HUB_SANDBOX_ADDRESS", "https://api.vercel.com").rstrip("/")
REPOSITORY = "https://github.com/v3dqnt/Vivianne-Rust.git"
STEP = float(os.environ.get("HUB_SANDBOX_STEP", "10"))
# The longest a session may run on Vercel's Hobby plan.
MINUTES = 45
BUILD = f"""set -eu
sudo apt-get update -q
sudo apt-get install -yq --no-install-recommends git curl ca-certificates build-essential pkg-config cmake clang libasound2-dev libdbus-1-dev bubblewrap
# The agent's commands are confined with it: a machine whose kernel refuses it would fail every job.
bwrap --ro-bind / / --unshare-net true
at=$(mktemp -d)
export RUSTUP_HOME=$at/rustup CARGO_HOME=$at/cargo
curl -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
git clone -q --depth 1 --branch "$BRANCH" {REPOSITORY} "$at/src"
cd "$at/src"
"$CARGO_HOME/bin/cargo" build --release --locked -p vivianne-cli
sudo install -m 755 target/release/viv /usr/local/bin/viv
cd / && rm -rf "$at"
# A version from before cloud machines would build, and then every machine would come to nothing.
echo '{{}}' | viv work --cloud --setup 2>&1 | grep -q "not what the service gives"
"""
# Only the end of what it printed is wanted, and only if it failed.
RUN = 'bash -c "$BUILD" >/tmp/build.log 2>&1 || { tail -c 3000 /tmp/build.log; exit 1; }'


class Vercel:
    def __init__(self, token, team):
        self.token, self.team = token, team

    def ask(self, method, path, body=None, query=None):
        query = urllib.parse.urlencode({"teamId": self.team, **(query or {})})
        request = urllib.request.Request(
            f"{ADDRESS}{path}?{query}",
            method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"authorization": f"Bearer {self.token}", "content-type": "application/json"},
        )
        for tried in range(5):
            try:
                with urllib.request.urlopen(request, timeout=60) as reply:
                    text = reply.read().decode(errors="replace")
                    # A command's output comes a line at a time.
                    if path.endswith("/logs"):
                        return [json.loads(line) for line in text.splitlines() if line.strip()]
                    return json.loads(text or "{}")
            except urllib.error.HTTPError as error:
                # Only a read may be sent twice.
                if error.code < 500 or method != "GET" or tried == 4:
                    sys.exit(f"Vercel said {error.code}: {error.read()[:400].decode(errors='replace')}")
            except OSError as error:
                if method != "GET" or tried == 4:
                    sys.exit(f"Vercel could not be reached: {error}")
            time.sleep(STEP)


def wait(look, good, bad, minutes):
    """Asks until the answer is one of `good`."""
    end = time.monotonic() + minutes * 60
    while (now := look()) not in good:
        if now in bad or time.monotonic() > end:
            sys.exit(f"Stopped waiting: Vercel says it is {now}.")
        time.sleep(STEP)
    return now


def main():
    if len(sys.argv) != 2 or not re.fullmatch(r"[\w][\w./-]*", sys.argv[1]):
        sys.exit(__doc__)
    branch = sys.argv[1]
    token = os.environ.get("HUB_SANDBOX_TOKEN") or getpass.getpass("Vercel token (not shown): ").strip()
    team = os.environ.get("HUB_SANDBOX_TEAM") or input("Team id: ").strip()
    project = os.environ.get("HUB_SANDBOX_PROJECT") or input("Project id: ").strip()
    vercel = Vercel(token, team)
    name = time.strftime("viv-build-%Y%m%d-%H%M%S")
    made = vercel.ask("POST", "/v3/sandboxes", {
        "projectId": project, "name": name, "image": "vercel/sandbox/ubuntu",
        "resources": {"vcpus": 4}, "timeout": MINUTES * 60_000, "persistent": False,
    })
    session = f"/v2/sandboxes/sessions/{made['session']['id']}"
    print(f"Building {branch} on {name}. This takes a while.", flush=True)
    try:
        wait(lambda: vercel.ask("GET", session)["session"]["status"], ("running",), ("failed", "aborted", "stopped"), 10)
        run = vercel.ask("POST", f"{session}/cmd", {
            "command": "bash", "args": ["-c", RUN], "env": {"BRANCH": branch, "BUILD": BUILD}, "wait": False,
        })
        build = f"{session}/cmd/{run['command']['id']}"

        def code():
            done = vercel.ask("GET", build)["command"]["exitCode"]
            if done is None and vercel.ask("GET", session)["session"]["status"] != "running":
                sys.exit(f"The build machine ended before the build did. It has {MINUTES} minutes.")
            return "going" if done is None else done

        limit = time.monotonic() + MINUTES * 60
        while (end := code()) == "going" and time.monotonic() < limit:
            time.sleep(STEP)
        if end != 0:
            said = "".join(line.get("data", "") for line in vercel.ask("GET", f"{build}/logs") if isinstance(line.get("data"), str))
            sys.exit(f"The build failed ({end}):\n{said[-3000:]}")
        # 0: it is kept until it is deleted. One that expired would stop every machine.
        taken = vercel.ask("POST", f"{session}/snapshot", {"expiration": 0})["snapshot"]["id"]
        wait(lambda: vercel.ask("GET", f"/v2/sandboxes/snapshots/{taken}")["snapshot"]["status"],
             ("created",), ("failed", "deleted"), 30)
    finally:
        vercel.ask("DELETE", f"/v2/sandboxes/{name}", query={"projectId": project})
    print(f"Done. Set HUB_SANDBOX_SNAPSHOT to {taken}")


main()
