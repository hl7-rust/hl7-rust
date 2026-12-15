#!/usr/bin/env bash
# Sample the build volume after free-disk-space.sh, including tool installation.
# Each hosted job has its own RUNNER_TEMP. Keep the sampler off the step's pipes.
set -eu -o pipefail
samples="$RUNNER_TEMP/disk-free-kib"

sample() {
  df -Pk . | awk 'NR == 2 { print $4 }'
}

case "$1" in
  start)
    sample > "$samples"
    (
      while sleep 1 && [[ ! -e "$samples.done" ]]; do
        sample >> "$samples"
      done
    ) </dev/null >/dev/null 2>&1 &
    ;;
  report)
    touch "$samples.done"
    sample >> "$samples"
    awk '
      NR == 1 { start = low = $1 }
      $1 < low { low = $1 }
      END {
        if (NR < 3) {
          print "::warning::No intermediate disk samples"
          exit
        }
        printf "disk KiB: start=%.0f minimum=%.0f final=%.0f samples=%d\n", start, low, $1, NR
      }
    ' "$samples"
    ;;
  *) echo "usage: disk-samples.sh start|report" >&2; exit 2 ;;
esac
