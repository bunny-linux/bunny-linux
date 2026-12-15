#!/bin/sh
# bunny hardware suggests [build] makeopts from the threads and memory.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "The suggestion"
b hardware
status_is "bunny hardware works" 0
expect "it has a [build] block" "[build]"
threads=$(nproc)
mem_gb=$(awk '/^MemTotal:/ {print int($2 / 1024 / 2048)}' /proc/meminfo)
jobs=$threads
[ "$mem_gb" -lt "$jobs" ] && jobs=$mem_gb
[ "$jobs" -lt 1 ] && jobs=1
expect "it's the smaller of threads and memory/2 GB (-j$jobs)" "makeopts = \"-j$jobs -l$jobs\""
look "$(printf '%s' "$out" | grep makeopts)"

section "Pasted into the config, the plan shows it"
config
printf '\n[build]\nmakeopts = "-j%s -l%s"\n' "$jobs" "$jobs" >> bunny.toml
b plan bunny.toml
expect "the plan shows the compile jobs" "MAKEOPTS"
finish
