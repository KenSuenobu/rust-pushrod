#!/usr/bin/env bash
#
# Runs Chassis.  With no arguments it opens the Chassis window; with a subcommand it runs the
# command-line generator (`generate` or `check`).
#
# Usage: ./chassis.sh [generate|check [project directory]]

cargo run -p pushrod-chassis -- "$@"
