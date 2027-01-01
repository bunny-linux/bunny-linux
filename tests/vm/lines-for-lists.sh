#!/bin/sh
# What's set up on the system but not in bunny.toml (a package, a service, a
# repository): bunny plan and bunny status show the lines that add it to the
# config, and those lines work when they're pasted where bunny says.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
# shellcheck disable=SC2016 # the ` in the texts are bunny's own
. "$HOME/lib.sh"

# Not bunny-…: bunny takes services and repos.conf files with that name for
# its own, and rightly doesn't list them as set up by someone else.
service=by-hand-service
repo=by-hand-repo
package=sys-apps/less

# The block of lines in bunny's last output that goes in the list $1.
lines_for() {
    printf '%s\n' "$out" | awk -v key="$1" '
        index($0, "`" key "`:") { found = 1; next }
        found && /^    / { sub(/^    /, ""); print; copied = 1; next }
        copied { exit }
    '
}
# Pastes the lines in $2 right after the [ of the list $1, as bunny says.
paste_into() {
    awk -v key="$1" -v lines="$2" '
        !done && index($0, key " = [") == 1 {
            start = length(key " = [")
            print substr($0, 1, start)
            print lines
            print substr($0, start + 1)
            done = 1
            next
        }
        { print }
    ' bunny.toml > bunny.new && mv bunny.new bunny.toml
}

config
for key in repositories services packages; do
    grep -q "^$key = \[" bunny.toml && continue
    { echo "$key = []"; cat bunny.toml; } > bunny.new && mv bunny.new bunny.toml
done
if grep -q "\"$package\"" bunny.toml; then
    fail "$package isn't in the config yet" "bunny import wrote it: use another one"
fi

section "Three things set up outside bunny"
doas tee "/etc/init.d/$service" >/dev/null <<'EOF'
#!/sbin/openrc-run
description="A stand-in for a service turned on by hand"
start() { return 0; }
stop() { return 0; }
EOF
doas chmod 755 "/etc/init.d/$service"
doas rc-update add "$service" default >/dev/null
doas mkdir -p "/var/db/repos/$repo/profiles" "/var/db/repos/$repo/metadata" \
    /etc/portage/repos.conf
echo "$repo" | doas tee "/var/db/repos/$repo/profiles/repo_name" >/dev/null
printf 'masters = gentoo\n' | doas tee "/var/db/repos/$repo/metadata/layout.conf" >/dev/null
printf '[%s]\nlocation = /var/db/repos/%s\nauto-sync = no\n' "$repo" "$repo" \
    | doas tee "/etc/portage/repos.conf/$repo.conf" >/dev/null
echo "$package" | doas tee -a /var/lib/portage/world >/dev/null

b status bunny.toml
expect "status names the service" "Also starting at boot, not in your config: $service"
expect "status shows its line" "                  \"$service\","
expect "and the other way out" "Or turn it off with rc-update."
refuse "no panic" "panicked at"

b plan bunny.toml
status_is "plan works" 0
refuse "no panic" "panicked at"
expect "the package's line" "    \"$package\","
expect "the service's line" "    \"$service\","
expect "the repository's line" "    \"$repo\","
expect "what the name alone is enough for" "https://repos.gentoo.org"
look "how it reads: $(printf '%s\n' "$out" | sed -n '/^Also set up/,$p' | tr '\n' '|')"

section "The lines work, pasted where bunny says"
for key in packages services repositories; do
    lines=$(lines_for "$key")
    if [ -n "$lines" ]; then pass "lines to copy for $key"
    else fail "lines to copy for $key" "none found in the plan"; show; fi
    paste_into "$key" "$lines"
done
b check bunny.toml
status_is "bunny check finds no problems" 0
b plan bunny.toml
status_is "plan works" 0
refuse "the package stays" "- $package"
refuse "the service isn't listed any more" "· $service"
refuse "the repository isn't listed any more" "· $repo"
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch worked" 0
if grep -qx "$package" /var/lib/portage/world; then pass "the package is still kept"
else fail "the package is still kept" "it isn't in Portage's world file"; fi
if rc-update show default | grep -q "$service"; then pass "the service still starts at boot"
else fail "the service still starts at boot" "$(rc-update show default)"; fi

# failure case: pasting into a list that isn't there would be a mistake, so
# bunny shows a whole list, for the top of the file.
section "A config without a services list"
printf 'packages = ["%s"]\n\n[boot]\nundo_entry = false\n' "$package" > small.toml
b plan small.toml
expect "it says where" "at the top of"
expect "it shows a whole list" "    services = ["
{
    printf '%s\n' "$out" | sed -n '/^    services = \[/,/^    \]/p' | sed 's/^    //'
    cat small.toml
} > small-pasted.toml
b check small-pasted.toml
status_is "the pasted list works" 0
b plan small-pasted.toml
refuse "the service isn't listed any more" "· $service"
finish
