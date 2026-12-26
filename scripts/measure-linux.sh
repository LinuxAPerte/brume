#!/bin/sh
# Measures Brume on Linux, see benches/linux/main.rs. Not as root: the sandbox of the pages would not be the real one.
#   sh scripts/measure-linux.sh                                   everything, 5 rounds, about 25 minutes
#   sh scripts/measure-linux.sh --only times                      start, new tab, closed tab: 3 minutes
#   sh scripts/measure-linux.sh --only rest --seconds 60          memory and processor
#   sh scripts/measure-linux.sh --only page --seconds 20          memory and processor of one empty page
#   sh scripts/measure-linux.sh --with --native                   with an option of the browser
#   sh scripts/measure-linux.sh --program <brume> --rounds 5      another version, to compare
set -eu
cd "$(dirname "$0")/.."
exec cargo bench --locked --bench linux -- "$@"
