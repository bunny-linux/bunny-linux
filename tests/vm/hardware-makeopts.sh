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
# bunny import already writes a [build] table (and maybe a makeopts line):
# replace the line under it rather than adding a second [build].
current=$(sed -n 's/^makeopts = "\(.*\)"$/\1/p' bunny.toml | head -n 1)
sed -i '/^makeopts = /d' bunny.toml
config_add build "makeopts = \"-j$jobs -l$jobs\""
b plan bunny.toml
status_is "the plan reads it" 0
refuse "no mistake in bunny.toml" "has a mistake in it"
if [ "$current" = "-j$jobs -l$jobs" ]; then
    look "make.conf already says -j$jobs -l$jobs, so the plan has nothing to change"
else
    expect "the plan shows the compile jobs" "MAKEOPTS"
fi
finish
