#!/bin/bash
# Downloads the run recordings the game server has finished and the folder doesn't have yet.
#   RUNS_KEY=... tools/fetch_runs.sh                          # from the live game into runs/
#   RUNS_KEY=... tools/fetch_runs.sh http://localhost:3000 my-runs
# RUNS_KEY is the key the server runs with (Railway: the game service's variables).
set -euo pipefail
site="${1:-https://starodub.me/games/journey}"
dir="${2:-runs}"
: "${RUNS_KEY:?Set RUNS_KEY to the key the server runs with}"
auth="Authorization: Bearer $RUNS_KEY"
# Fetched first, so a wrong key or address stops the script here
list=$(curl -fsS -H "$auth" "$site/api/runs")
mkdir -p "$dir"
got=0
while IFS=$'\t' read -r name _bytes; do
    # Only plain recording names, so nothing lands outside the folder
    [[ $name =~ ^[A-Za-z0-9-]+\.jsonl\.gz$ ]] || continue
    [ -s "$dir/$name" ] && continue
    curl -fsS -H "$auth" -o "$dir/$name.tmp" "$site/api/runs/$name"
    mv "$dir/$name.tmp" "$dir/$name"
    got=$((got + 1))
done <<< "$list"
echo "Downloaded $got new run(s) into $dir/"
