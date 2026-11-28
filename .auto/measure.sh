#!/usr/bin/env bash
echo "SLEEP-PROBE start $(date +%H:%M:%S) pid=$$ cwd=$PWD" > /d/Documents/git-repo/rs-nkf/.auto/probe.log
sleep 30
echo "SLEEP-PROBE end $(date +%H:%M:%S)" > /d/Documents/git-repo/rs-nkf/.auto/probe.log
echo "METRIC rnkf_ms=999999"
