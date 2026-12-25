"""Makes the Boat snapshot that the service starts cloud machines from (`HUB_BOAT_TEMPLATE`): Boat's own system with `viv`
in it, built there from the public repository. Run it again after a change to `viv`.

    python cloud/worker/template.py <branch> [name]

It asks for the Boat key and keeps it nowhere. The build machine is deleted at the end. Boat bills for the time it ran.
"""

import getpass
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

BOAT = os.environ.get("BOAT_ADDRESS", "https://boat.dev/api/v1").rstrip("/")
REPOSITORY = "https://github.com/v3dqnt/Vivianne-Rust.git"
STEP = float(os.environ.get("BOAT_STEP", "10"))
BUILD = f"""set -eu
sudo apt-get update -q
sudo apt-get install -yq --no-install-recommends git curl ca-certificates build-essential pkg-config cmake clang libasound2-dev libdbus-1-dev bubblewrap
at=$(mktemp -d)
export RUSTUP_HOME=$at/rustup CARGO_HOME=$at/cargo
curl -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
git clone -q --depth 1 --branch "$BRANCH" {REPOSITORY} "$at/src"
cd "$at/src"
"$CARGO_HOME/bin/cargo" build --release --locked -p vivianne-cli
sudo install -m 755 target/release/viv /usr/local/bin/viv
cd / && rm -rf "$at"
# A version from before cloud machines would build, and then every machine would come to nothing.
echo '{}' | viv work --cloud --setup 2>&1 | grep -q "not what the service gives"
"""


def ask(key, method, path, body=None, headers=None):
    request = urllib.request.Request(
        f"{BOAT}{path}",
        method=method,
        data=None if body is None else json.dumps(body).encode(),
        headers={"authorization": f"Bearer {key}", "content-type": "application/json", **(headers or {})},
    )
    for tried in range(5):
        try:
            with urllib.request.urlopen(request, timeout=60) as reply:
                return json.loads(reply.read() or b"{}")
        except urllib.error.HTTPError as error:
            # Only a read may be sent twice.
            if error.code < 500 or method != "GET" or tried == 4:
                sys.exit(f"Boat said {error.code}: {error.read()[:400].decode(errors='replace')}")
        except OSError as error:
            if method != "GET" or tried == 4:
                sys.exit(f"Boat could not be reached: {error}")
        time.sleep(STEP)


def wait(look, good, bad, minutes):
    """Asks until the answer is one of `good`."""
    end = time.monotonic() + minutes * 60
    while (now := look()) not in good:
        if now in bad or time.monotonic() > end:
            sys.exit(f"Stopped waiting: Boat says it is {now}.")
        time.sleep(STEP)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    branch = sys.argv[1]
    name = sys.argv[2] if len(sys.argv) > 2 else time.strftime("viv-%Y%m%d-%H%M")
    if not re.fullmatch(r"[\w][\w./-]*", branch) or not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,62}", name):
        sys.exit(__doc__)
    key = os.environ.get("HUB_BOAT_KEY") or getpass.getpass("Boat key (not shown): ").strip()
    made = ask(key, "POST", "/sandboxes", {"noEnv": True, "ttlSeconds": 3 * 3600, "visibility": "private", "name": f"{name}-build"})
    box = f"/sandboxes/{made['sandbox']['id']}"
    print(f"Building {branch} on {made['sandbox']['id']}. This takes a while.", flush=True)
    try:
        wait(lambda: ask(key, "GET", box)["sandbox"]["state"], ("ready", "idle", "running"), ("error", "cancelled", "archived"), 10)
        run = ask(key, "POST", f"{box}/commands", {"command": BUILD, "env": {"BRANCH": branch}, "detached": True})
        build = f"{box}/commands/{run['processId']}?tailBytes=3000"
        wait(lambda: ask(key, "GET", build)["status"], ("exited",), ("lost",), 160)
        done = ask(key, "GET", build)
        if done["exitCode"] != 0:
            sys.exit(f"The build failed:\n{done['stdout'][-1500:]}\n{done['stderr'][-1500:]}")
        ask(key, "POST", "/saved-snapshots", {"sandboxId": made["sandbox"]["id"], "name": name})
        wait(lambda: ask(key, "GET", f"/saved-snapshots/{name}")["snapshot"]["status"], ("ready",), ("failed",), 60)
    finally:
        ask(key, "DELETE", box, headers={"X-Ascii-Confirm-Delete": made["sandbox"]["id"]})
    print(f"Done. Set HUB_BOAT_TEMPLATE to {name}")


main()
