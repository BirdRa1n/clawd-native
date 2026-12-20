#!/bin/bash
# Memory and CPU of a running process.
# Usage: tools/measure.sh <pid> <seconds>
# CPU is in % of one core. WindowServer draws the pet, so its total is printed too: compare it
# with a run without the pet, because it includes every other app.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "usage: $0 <pid> <seconds>" >&2
  exit 2
fi
pid=$1
seconds=$2

cpu_seconds() { # [[dd-]hh:]mm:ss.cc to seconds
  ps -o cputime= -p "$1" | awk -F'[-:]' '{ for (i = 1; i <= NF; i++) t = t * (i == 2 && NF == 4 ? 24 : i == 1 ? 1 : 60) + $i; print t }'
}
percent() { awk -v a="$1" -v b="$2" -v s="$seconds" 'BEGIN { printf "%.2f", (b - a) * 100 / s }'; }

server=$(pgrep -x WindowServer)
own_before=$(cpu_seconds "$pid")
server_before=$(cpu_seconds "$server")
sleep "$seconds"
own_after=$(cpu_seconds "$pid")
server_after=$(cpu_seconds "$server")
memory=$(footprint "$pid" | awk '/phys_footprint:/ { print $2, $3 }')

echo "memory $memory | cpu $(percent "$own_before" "$own_after")% | WindowServer $(percent "$server_before" "$server_after")%"
