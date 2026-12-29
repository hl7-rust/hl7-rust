#!/usr/bin/env bash
# Free disk space on a GitHub-hosted ubuntu-latest runner before a Rust
# build, only when available space is below NEED_GIB (default 40 GiB).
#
# Called from ci.yml's `checks`, `msrv`, `coverage`, and `sbom` jobs (and
# mutation.yml) before installing toolchains. Reclaims preinstalled runner
# toolchains one directory at a time and stops as soon as the threshold is
# met. `df -h .` before and after makes the effect checkable in the job log.

set -eu -o pipefail

NEED_GIB="${1-40}"
if [[ $# -gt 1 || ! $NEED_GIB =~ ^[1-9][0-9]*$ ]] || ! [ "$NEED_GIB" -gt 0 ]; then
  echo "usage: free-disk-space.sh [positive-GiB]" >&2
  exit 2
fi

avail_gib() {
  # Use the same volume as disk-samples.sh. A failed measurement must
  # never count as a request to remove preinstalled tools.
  df -Pk . | awk 'NR==2 && $4 ~ /^[0-9]+$/ {print int($4 / 1048576); ok=1} END {exit !ok}'
}

echo "--- disk before (target: ${NEED_GIB} GiB free) ---"
df -h .

available=$(avail_gib)
if [ "$available" -ge "$NEED_GIB" ]; then
  echo "disk free >= ${NEED_GIB} GiB; skipping cleanup"
  exit 0
fi

free() {
  # "$1" is a path, "$2" is what it is, for the log.
  available=$(avail_gib)
  if [ "$available" -ge "$NEED_GIB" ]; then
    return 0
  fi
  if [ -e "$1" ] && sudo rm -rf "$1"; then
    echo "freed: $2 ($1)"
  fi
}

free /usr/local/lib/android "Android SDK"
free /usr/share/dotnet ".NET SDK"
free /usr/local/.ghcup "GHC/Haskell toolchain (ghcup)"
free /opt/ghc "GHC/Haskell toolchain"
free /usr/local/share/powershell "PowerShell"
free /usr/local/share/chromium "Chromium"
free /opt/hostedtoolcache/CodeQL "CodeQL bundle"
free /usr/local/lib/node_modules "global npm packages"

# Reclaim preloaded Docker images when disk is low; container checks use
# rootless Podman (see .github/workflows/container.yml), not Docker.
available=$(avail_gib)
if [ "$available" -lt "$NEED_GIB" ] && command -v docker >/dev/null 2>&1; then
  if docker image prune --all --force >/dev/null 2>&1; then
    echo "freed: preloaded Docker images"
  fi
fi

echo "--- disk after ---"
df -h .
