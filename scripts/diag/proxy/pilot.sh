#!/bin/bash
# agent-job script: judge labels, then the pilot patches, in one run
S0=$SECONDS; bash scripts/diag/proxy/label.sh || exit 1
echo "labels done at $((SECONDS - S0)) s"
LIMIT=$((3250 - (SECONDS - S0))) bash scripts/diag/proxy/meas.sh
