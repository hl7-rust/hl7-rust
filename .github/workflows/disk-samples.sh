#!/usr/bin/env bash
# Sample the build volume after free-disk-space.sh, including tool installation.
# Each hosted job has its own RUNNER_TEMP. Keep the sampler off the step's pipes.
set -eu -o pipefail
samples="$RUNNER_TEMP/disk-free-kib"

sample() {
  local reading
  if reading=$(df -Pk . | awk 'NR == 2 { print $4 }') && [[ $reading =~ ^[0-9]+$ ]]; then
    echo "$reading"
  else
    # Keep a failed measurement in the series so it cannot shift the baseline.
    echo invalid
  fi
}

case "${1:-}" in
  start)
    rm -f "$samples.done" "$samples.pid"
    sample > "$samples"
    env -u RUNNER_TRACKING_ID bash "$0" collect </dev/null >/dev/null 2>&1 &
    echo "$!" > "$samples.pid"
    ;;
  collect)
    while sleep 1 && [[ ! -e "$samples.done" ]]; do
      sample >> "$samples"
    done
    ;;
  report)
    touch "$samples.done"
    if [[ -f "$samples.pid" ]]; then
      pid=$(<"$samples.pid")
      kill "$pid" 2>/dev/null || true
      for _ in 1 2 3 4 5 6 7 8 9 10; do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
      done
    fi
    sample >> "$samples"
    rm -f "$samples.pid" "$samples.done"
    awk '
      !/^[0-9]+$/ { invalid = 1 }
      { val = $1 + 0 }
      NR == 1 { start = low = val }
      val < low { low = val }
      END {
        if (invalid) {
          print "::warning::Invalid disk sample"
          exit
        }
        if (NR < 3) {
          print "::warning::No intermediate disk samples"
          exit
        }
        printf "disk KiB: start=%.0f minimum=%.0f final=%.0f samples=%d peak_used=%.0f\n", start, low, val, NR, start-low
      }
    ' "$samples"
    ;;
  *) echo "usage: disk-samples.sh start|report" >&2; exit 2 ;;
esac
