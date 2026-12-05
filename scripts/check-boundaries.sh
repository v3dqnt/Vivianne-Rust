#!/usr/bin/env bash
# R1.1: the crate graph. Each crate may depend on the workspace crates listed here and no others. A new edge
# changes this file and docs/architecture.md together.
set -euo pipefail
cd "$(dirname "$0")/.."

declare -A ALLOWED=(
  [ai]=""
  [core]=""
  [projects]="core"
  [hub]="projects"
  [hub-client]="projects ai"
  [sandbox]=""
  [attachments]="core"
  [context]="core"
  [plugins]=""
  [app-api]=""
  [tools]="sandbox"
  [telemetry]="ai"
  [providers]="core ai"
  [runtime]="core ai providers tools attachments context"
  [memory]="ai core tools"
  [multiplayer]="ai core tools"
  [remote]="ai core memory providers runtime tools"
  [cli]="core providers runtime tools remote ai attachments"
  [addon]="host core"
  [host]="core ai providers tools runtime memory multiplayer remote telemetry attachments projects hub-client"
  [ui-base]="host memory multiplayer remote core ai telemetry providers runtime tools"
  [ui-git]="ui-base ai tools providers runtime"
  [ui-home]="ui-base core providers remote runtime"
  [ui-panels]="ui-base tools runtime core"
  [ui-signin]="ui-base providers ui-panels"
  [ui-characters]="ui-base"
  [ui-settings]="ui-base ai core providers remote runtime telemetry tools ui-panels ui-signin ui-characters"
  [ui-explore]="ui-base hub-client projects"
  [ui-usage]="ui-base ai providers"
  [ui-chat]="host ui-base ai core memory multiplayer providers runtime telemetry tools ui-settings ui-signin"
  [shell]="host ui-usage ui-base ui-chat ui-explore ui-settings ui-characters ui-signin ui-panels ui-home ui-git hub-client projects memory multiplayer remote core ai telemetry providers runtime tools attachments"
)

fail=0
for dir in crates/*/; do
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

# R1.7: every folder under crates/ and docs/ has a README.md.
while IFS= read -r d; do
  [ -f "$d/README.md" ] || { echo "readme: $d has no README.md"; fail=1; }
done < <(find crates docs -type d -not -path '*/target*' -not -path '*/node_modules*' -not -path '*/.git*')

exit "$fail"
