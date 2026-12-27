#!/usr/bin/env bash
# Looks for secrets in every commit and in the files of the working tree.
# Run it as `mise run secrets`.
set -euo pipefail

cd "$(dirname "$0")/../.."

# --verbose names the file and the line, --redact keeps the secret out of the log.
gitleaks git --no-banner --no-color --redact --verbose --log-level=warn .
gitleaks dir --no-banner --no-color --redact --verbose --log-level=warn .
