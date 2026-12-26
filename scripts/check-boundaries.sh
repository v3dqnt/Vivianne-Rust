#!/usr/bin/env bash
# R1.1: the crate graph. Each crate may depend on the workspace crates listed here and no others. A new edge
# changes this file and docs/architecture.md together. `cloud/` holds what runs on the server (the hub, the database
# migrations): the app's crates may never list it under [dependencies] (the tests may, as a dev-dependency), because
# no app crate lists `hub` in its allowed set below.
set -euo pipefail
cd "$(dirname "$0")/.."

declare -A ALLOWED=(
  [ai]="lab"
  [core]=""
  [projects]="core"
  [swarm]="projects"
  [realtime]="swarm"
  [facts]=""
  [hub]="projects facts"
  [hub-client]="projects ai"
  [metering]=""
  [bots]="core"
  [voice]=""
  [voice-io]="voice"
  [pointer]=""
  [pointer-win]="pointer"
  [sandbox]=""
  [attachments]="core"
  [context]="core"
  [plugins]=""
  [app-api]=""
  [git]="sandbox"
  [tools]="sandbox pointer pointer-win git"
  [interaction]="tools"
  [telemetry]="ai"
  [providers]="core ai"
  [lab]=""
  [runtime]="core ai providers tools attachments context interaction lab"
  [memory]="ai core facts tools"
  [multiplayer]="ai core tools"
  [remote]="ai app-api core memory providers runtime tools"
  [cli]="hub-client host core providers runtime tools remote ai attachments interaction app-api lab"
  [addon]="host core"
  [host]="core ai providers tools runtime memory multiplayer remote telemetry attachments projects hub-client interaction realtime swarm voice voice-io git bots"
)

fail=0
for dir in crates/*/ cloud/*/; do
  name="$(basename "$dir")"
  manifest="$dir/Cargo.toml"
  [ -f "$manifest" ] || continue
  if [ -z "${ALLOWED[$name]+x}" ]; then
    echo "boundary: crate '$name' is not in scripts/check-boundaries.sh"
    fail=1
    continue
  fi
  # Workspace dependencies in [dependencies] only (not [dev-dependencies]).
  deps="$(awk '/^\[/{s=$0} s=="[dependencies]" && /^vivianne-/{sub(/^vivianne-/,""); split($0,a,/[ .=]/); print a[1]}' "$manifest")"
  for dep in $deps; do
    case " ${ALLOWED[$name]} " in
      *" $dep "*) ;;
      *) echo "boundary: crate '$name' depends on '$dep', which R1.1 does not allow"; fail=1 ;;
    esac
  done
done

# R1.7: every folder under crates/, cloud/ and docs/ has a README.md.
while IFS= read -r d; do
  [ -f "$d/README.md" ] || { echo "readme: $d has no README.md"; fail=1; }
done < <(find crates cloud docs -type d -not -path '*/target*' -not -path '*/node_modules*' -not -path '*/.git*')

exit "$fail"
