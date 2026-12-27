#!/usr/bin/env bash
# Records a change, then rebuilds the changelogs with it.
# Run it as `mise run change -- -j <changelog> -k <kind> -b <text>`.
set -euo pipefail

cd "$(dirname "$0")/../.."

changie new "$@"
mise run changelog
