"""Checks that a Vercel Sandbox can confine the agent's commands, and makes the snapshot that the service starts cloud
machines from (`HUB_SANDBOX_SNAPSHOT`): Vercel's Ubuntu with the Linux `viv` that CI built.

    python cloud/worker/template.py --check         # only the check: a few minutes, nothing is kept
    python cloud/worker/template.py <path to viv>   # the check, then the snapshot

It takes `HUB_SANDBOX_TOKEN` (a Vercel access token), `HUB_SANDBOX_TEAM` and `HUB_SANDBOX_PROJECT` from the
environment, or asks. It keeps the token nowhere, and the token never reaches a machine. The machines it makes are
deleted at the end. Vercel counts the time they ran, and keeping the snapshot.
"""

import contextlib
import getpass
import gzip
import hashlib
import io
import json
import os
import sys
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request

ADDRESS = os.environ.get("HUB_SANDBOX_ADDRESS", "https://api.vercel.com").rstrip("/")
STEP = float(os.environ.get("HUB_SANDBOX_STEP", "3"))
IMAGE = "vercel/sandbox/ubuntu"
MINUTES = 30

INFO = """id; grep ^Cap /proc/self/status; uname -m; ldd --version | head -n 1; sudo -n true && echo "sudo without a password: yes" """
INSTALL = """set -e
sudo apt-get update -q
sudo apt-get install -yq --no-install-recommends bubblewrap ca-certificates curl git libasound2t64 libdbus-1-3
"""
# The arguments of `bwrap_args` in `crates/sandbox/src/confine.rs`, run as the user the agent runs as. The folder is
# outside /tmp, which a command gets an empty one of.
CONFINE = """set -u
fail() { echo "bwrap check failed: $1"; exit 1; }
[ "$(id -u)" != 0 ] || fail "run as root, which says nothing about the agent's user"
# As the service starts `viv`: the sandbox's user is handed capabilities, and `bwrap` refuses to start with any.
bwrap() { setpriv --no-new-privs --inh-caps=-all --ambient-caps=-all bwrap "$@"; }
base="--ro-bind / / --dev /dev --unshare-pid --unshare-ipc --new-session --proc /proc --tmpfs /run
 --unsetenv DBUS_SESSION_BUS_ADDRESS --unsetenv SSH_AUTH_SOCK --die-with-parent"
# As `confine.rs` does for a rented machine: only where nothing but the new /proc is refused, without it.
kept=
said=$(bwrap $base --unshare-net -- true 2>&1) || case $said in
  *"Can't mount proc "*) kept=1; base="${base/'--proc /proc '/} --unshare-user" ;;
  *) fail "$said" ;;
esac
work=$(mktemp -d /var/tmp/viv-check-XXXXXX); out=$(mktemp -d /var/tmp/viv-outside-XXXXXX)
writing="$base --tmpfs /tmp --bind $work $work"
bwrap $writing -- sh -c "echo a > $work/in" || fail "it cannot start a command that may write in its folder"
[ -f "$work/in" ] || fail "a write in the folder was lost"
bwrap $writing -- sh -c "echo a > $out/x" 2>/dev/null
[ ! -e "$out/x" ] || fail "a command wrote outside its folder"
bwrap $base --unshare-net -- true || fail "it cannot start a command that may only look"
bwrap $base --unshare-net -- sh -c "echo a > $work/looked" 2>/dev/null
[ ! -e "$work/looked" ] || fail "a command that may only look wrote a file"
[ "$(bwrap $base --unshare-net -- sh -c 'grep -c : /proc/net/dev')" = 1 ] || fail "a command that may only look has a network"
if [ -n "$kept" ]; then
  echo "A new /proc is refused here, so the host's is seen: checking that it shows nothing of other processes."
  plain="setpriv --inh-caps=-all --ambient-caps=-all"
  SECRET=1 $plain sleep 60 & other=$!
  sleep 1
  # The control: the same reads work from outside `bwrap`, so a refusal inside is its doing.
  $plain cat /proc/$other/environ >/dev/null || fail "the control could not read another process's environment"
  $plain ls /proc/$other/root/ >/dev/null || fail "the control could not read another process's files"
  for mode in "$writing" "$base --unshare-net"; do
    [ "$(bwrap $mode -- sh -c "[ -e /proc/$other ] && echo listed")" = listed ] || fail "the other process is not there to try"
    bwrap $mode -- sh -c "cat /proc/$other/environ" >/dev/null 2>&1 && fail "a command read another process's environment"
    bwrap $mode -- sh -c "ls /proc/$other/root/" >/dev/null 2>&1 && fail "a command reached another process's files"
    bwrap $mode -- sh -c "kill -0 $other" 2>/dev/null && fail "a command could signal another process"
  done
  kill $other
fi
rm -rf "$work" "$out"
echo "bwrap check passed"
"""
# A `viv` from before cloud machines would start, and then every machine would come to nothing.
SETUP = """grep -qa "Can't mount proc " /usr/local/bin/viv || { echo "this viv is older than the sandbox fix"; exit 1; }
echo '{}' | setpriv --no-new-privs --inh-caps=-all --ambient-caps=-all /usr/local/bin/viv work --cloud --setup 2>&1 | tee /tmp/setup.log
grep -q "not what the service gives" /tmp/setup.log"""
# The real `viv`, started as the service starts it, with made-up keys: nothing else here may get hold of them.
SEALED = """set -u
fail() { echo "the key check failed: $1"; kill ${viv:-} ${other:-} 2>/dev/null; exit 1; }
as="setpriv --no-new-privs --inh-caps=-all --ambient-caps=-all"
if sudo -n true 2>/dev/null; then echo "sudo works for this user, but not for what viv starts:"; fi
$as sudo -n true 2>/dev/null && fail "what viv starts can use sudo"
home=$(mktemp -d /var/tmp/viv-sealed-XXXXXX)
given='{"worker":"the-check","token":"canary-token","address":"http://127.0.0.1:9","keys":{"anthropic":"canary-key"}}'
echo "$given" | VIV_HOME=$home VIV_OFFLINE_SIGNINS=1 $as /usr/local/bin/viv work --cloud --setup >$home.log 2>&1 &
viv=$!
for i in $(seq 30); do grep -rqa the-check $home && break; sleep 1; done
grep -rqa the-check $home || { cat $home.log; fail "viv did not take what it was given"; }
sleep 2
kill -0 $viv || { cat $home.log; fail "viv did not stay up"; }
SECRET=1 $as sleep 60 </dev/null >/dev/null 2>&1 &
other=$!
sleep 1
# As a job's command is confined where a new /proc is refused, which leaves the most to see.
inside="$as bwrap --ro-bind / / --dev /dev --unshare-user --unshare-pid --die-with-parent --"
for read in "cat /proc/PID/environ" "ls /proc/PID/fd/" "ls /proc/PID/root/" "head -c0 /proc/PID/mem"; do
  $as ${read/PID/$viv} >/dev/null 2>&1 && fail "another program could: ${read/PID/viv}"
  $inside ${read/PID/$viv} >/dev/null 2>&1 && fail "a command could: ${read/PID/viv}"
  # The control: it works on a process that did not shut itself.
  case $read in *mem) ;; *) $as ${read/PID/$other} >/dev/null || fail "the control: ${read/PID/other}" ;; esac
done
$inside true || fail "bwrap did not start, so nothing above says anything"
grep -rqa canary- $home $home.log && fail "a key or the token was written to disk"
kill $viv $other
rm -rf $home $home.log
echo "key check passed"
"""
PUT = """set -e
echo "$SUM  /tmp/viv" | sha256sum -c -
sudo install -m 755 /tmp/viv /usr/local/bin/viv
rm /tmp/viv
"""


class Vercel:
    def __init__(self, token, team, project):
        self.token, self.team, self.project = token, team, project

    def ask(self, method, path, body=None, query=None, headers=None, timeout=60):
        query = urllib.parse.urlencode({"teamId": self.team, **(query or {})})
        raw = body if isinstance(body, bytes) or body is None else json.dumps(body).encode()
        request = urllib.request.Request(
            f"{ADDRESS}{path}?{query}",
            method=method,
            data=raw,
            headers={"authorization": f"Bearer {self.token}", "content-type": "application/json", **(headers or {})},
        )
        for tried in range(5):
            try:
                with urllib.request.urlopen(request, timeout=timeout) as reply:
                    text = reply.read().decode(errors="replace")
                    # A command's output comes a line at a time.
                    if path.endswith("/logs"):
                        return [json.loads(line) for line in text.splitlines() if line.strip()]
                    return json.loads(text or "{}")
            except urllib.error.HTTPError as error:
                if error.code == 413:
                    sys.exit("Vercel refused the upload as too large (413). Is the binary stripped?")
                # Only a read may be sent twice.
                if error.code < 500 or method != "GET" or tried == 4:
                    sys.exit(f"Vercel said {error.code}: {error.read()[:400].decode(errors='replace')}")
            except OSError as error:
                if method != "GET" or tried == 4:
                    sys.exit(f"Vercel could not be reached: {error}")
            time.sleep(STEP)

    def wait(self, path, key, good, bad, minutes):
        """Asks until the thing's status is `good`."""
        end = time.monotonic() + minutes * 60
        while (now := self.ask("GET", path)[key]["status"]) != good:
            if now in bad or time.monotonic() > end:
                sys.exit(f"Stopped waiting: Vercel says it is {now}.")
            time.sleep(STEP)

    @contextlib.contextmanager
    def machine(self, source):
        """A new sandbox, deleted afterwards whatever happens. Its session's path."""
        name = f"viv-build-{time.strftime('%Y%m%d-%H%M%S')}-{os.urandom(3).hex()}"
        made = self.ask("POST", "/v3/sandboxes", {
            "projectId": self.project, "name": name, "resources": {"vcpus": 2},
            "timeout": MINUTES * 60_000, "persistent": False, **source,
        })
        try:
            session = f"/v2/sandboxes/sessions/{made['session']['id']}"
            self.wait(session, "session", "running", ("failed", "aborted", "stopped"), 10)
            yield session
        finally:
            self.ask("DELETE", f"/v2/sandboxes/{name}", query={"projectId": self.project})

    def run(self, session, what, script, env=None):
        """Runs `script` there and prints the end of what it said. Stops here if it failed."""
        print(f"- {what}", flush=True)
        run = self.ask("POST", f"{session}/cmd", {
            "command": "bash", "args": ["-c", f"{{\n{script}\n}} 2>&1"], "env": env or {}, "wait": False,
        })
        command = f"{session}/cmd/{run['command']['id']}"
        # Vercel gives the exit code only to a call that asks to wait for it.
        end = self.ask("GET", command, query={"wait": "true"}, timeout=MINUTES * 60)["command"]["exitCode"]
        if end is None:
            sys.exit(f"The machine ended before `{what}` did.")
        said = "".join(line.get("data", "") for line in self.ask("GET", f"{command}/logs")
                       if isinstance(line.get("data"), str))
        print(said[-3000:].rstrip(), flush=True)
        if end != 0:
            sys.exit(f"Failed ({end}): {what}. No snapshot to use.")


def packed(binary):
    """A `.tar.gz` holding the file as `viv`."""
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode="wb", mtime=0) as zipped, tarfile.open(fileobj=zipped, mode="w") as tar:
        info = tarfile.TarInfo("viv")
        info.size, info.mode = len(binary), 0o755
        tar.addfile(info, io.BytesIO(binary))
    return out.getvalue()


def main():
    if len(sys.argv) != 2 or (sys.argv[1].startswith("-") and sys.argv[1] != "--check"):
        sys.exit(__doc__)
    binary = None
    if sys.argv[1] != "--check":
        with open(sys.argv[1], "rb") as file:
            binary = file.read()
        if binary[:4] != b"\x7fELF":
            sys.exit("That is not a Linux program. Use the `viv` from the CI artifact.")
    token = os.environ.get("HUB_SANDBOX_TOKEN") or getpass.getpass("Vercel token (not shown): ").strip()
    team = os.environ.get("HUB_SANDBOX_TEAM") or input("Team id: ").strip()
    project = os.environ.get("HUB_SANDBOX_PROJECT") or input("Project id: ").strip()
    vercel = Vercel(token, team, project)

    with vercel.machine({"image": IMAGE}) as session:
        vercel.run(session, "the machine", INFO)
        vercel.run(session, "installing what `viv` needs", INSTALL)
        vercel.run(session, "confining commands as the agent does", CONFINE)
        if binary is None:
            print("The sandbox can confine commands. Nothing was kept.")
            return
        print(f"- sending viv ({len(binary) // 1_000_000} MB)", flush=True)
        vercel.ask("POST", f"{session}/fs/write", packed(binary),
                   headers={"content-type": "application/gzip", "x-cwd": "/tmp"}, timeout=600)
        vercel.run(session, "putting viv in place", PUT, {"SUM": hashlib.sha256(binary).hexdigest()})
        vercel.run(session, "viv knows cloud machines", SETUP)
        vercel.run(session, "viv keeps its keys to itself", SEALED)
        # 0: it is kept until it is deleted. One that expired would stop every machine.
        taken = vercel.ask("POST", f"{session}/snapshot", {"expiration": 0}, timeout=600)["snapshot"]["id"]

    try:
        vercel.wait(f"/v2/sandboxes/snapshots/{taken}", "snapshot", "created", ("failed", "deleted"), 30)
        print("Starting a machine from the snapshot, as the service will.")
        with vercel.machine({"source": {"type": "snapshot", "snapshotId": taken}}) as session:
            vercel.run(session, "confining commands", CONFINE)
            vercel.run(session, "viv starts", SETUP)
            vercel.run(session, "viv keeps its keys to itself", SEALED)
    except BaseException:
        # One that does not work is not left to be paid for, or used.
        vercel.ask("DELETE", f"/v2/sandboxes/snapshots/{taken}")
        raise
    print(f"Done. Set HUB_SANDBOX_SNAPSHOT to {taken}")


main()
