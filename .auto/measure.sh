#!/usr/bin/env bash
PROBE=/d/Documents/git-repo/rs-nkf/.auto/probe.log
echo "PROBE $(date +%H:%M:%S) pid=$$ cwd=$PWD home=$HOME argv0=$0 path=${PATH:0:80}" >> "$PROBE" 2>>"$PROBE"
echo "METRIC rnkf_ms=999999" >> "$PROBE"
echo "METRIC rnkf_ms=999999"
echo "METRIC nkf_ms=999999"
echo "PROBE-DONE $(date +%H:%M:%S)" >> "$PROBE"
