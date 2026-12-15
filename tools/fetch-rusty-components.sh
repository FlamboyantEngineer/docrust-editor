#!/usr/bin/env bash
# Checks out rusty-components beside this repository at the commit tools/rusty-components.rev pins.
# The repository uses SHA-256 objects, which Cargo's git dependencies cannot fetch, so the
# workspace reaches it by path (../rusty-components). An existing checkout is moved to the pin.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
rev="$(tr -d '[:space:]' < "$root/tools/rusty-components.rev")"
dest="$root/../rusty-components"
if [ ! -d "$dest/.git" ]; then
  git init -q --object-format=sha256 "$dest"
  git -C "$dest" remote add origin https://github.com/FlamboyantEngineer/rusty-components.git
fi
git -C "$dest" fetch -q --depth=1 origin "$rev"
git -C "$dest" checkout -q --detach "$rev"
echo "rusty-components at $(git -C "$dest" rev-parse --short HEAD)"
