#!/bin/bash
# Memory and CPU of a running process, or what a command costs the window server.
# Usage: tools/measure.sh <pid> <seconds>
#        tools/measure.sh compare <rounds> <seconds> <command> [arguments]
# CPU is in % of one core. WindowServer draws the pet, so its total is printed too, with every
# other app in it. `compare` starts and stops the command in turns and prints the difference.
set -euo pipefail

usage() { sed -n '3,4s/^# //p' "$0" >&2; exit 2; }

cpu_seconds() { # [[dd-]hh:]mm:ss.cc to seconds
  ps -o cputime= -p "$1" | awk -F'[-:]' '{ for (i = 1; i <= NF; i++) t = t * (i == 2 && NF == 4 ? 24 : i == 1 ? 1 : 60) + $i; print t }'
}
percent() { awk -v a="$1" -v b="$2" -v s="$seconds" 'BEGIN { printf "%.2f", (b - a) * 100 / s }'; }
server_percent() {
  local before
  before=$(cpu_seconds "$server")
  sleep "$seconds"
  percent "$before" "$(cpu_seconds "$server")"
}

server=$(pgrep -x WindowServer)
if [ "${1:-}" = compare ]; then
  [ $# -ge 4 ] || usage
  rounds=$2 seconds=$3
  shift 3
  child=
  trap '[ -z "$child" ] || kill "$child" 2>/dev/null' EXIT
  for ((round = 0; round < rounds; round++)); do
    without=$(server_percent)
    "$@" &
    child=$!
    sleep 3
    with=$(server_percent)
    kill "$child"
    wait "$child" 2>/dev/null || true
    child=
    sleep 1
    awk -v a="$without" -v b="$with" 'BEGIN { printf "%.2f\n", b - a }'
  done | sort -n | awk '{ v[NR] = $1 } END {
    m = NR % 2 ? v[(NR + 1) / 2] : (v[NR / 2] + v[NR / 2 + 1]) / 2
    printf "WindowServer increase: median %.1f%%, range %.1f to %.1f%%\n", m, v[1], v[NR] }'
  exit
fi

[ $# -eq 2 ] || usage
pid=$1
seconds=$2
own_before=$(cpu_seconds "$pid")
server_before=$(cpu_seconds "$server")
sleep "$seconds"
own_after=$(cpu_seconds "$pid")
server_after=$(cpu_seconds "$server")
memory=$(footprint "$pid" | awk '/phys_footprint:/ { print $2, $3 }')

echo "memory $memory | cpu $(percent "$own_before" "$own_after")% | WindowServer $(percent "$server_before" "$server_after")%"
