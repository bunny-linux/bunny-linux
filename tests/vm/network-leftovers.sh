#!/bin/sh
# After moving to NetworkManager, the old network service (the VM's dhcpcd)
# stops starting at boot even though its package stays installed, without
# cutting the connection the switch runs over. NetworkManager is a stand-in
# start script (compiling the real one takes too long); it's never started.
# failure case: NetworkManager in services but not installed: the old network stays at boot
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

config
# The network services the VM starts at boot (what bunny counts as one).
nets=$(ls /etc/runlevels/default | grep -E '^(dhcpcd|iwd|wpa_supplicant|connman|net\..+)$' | grep -vx 'net.lo')
if [ -z "$nets" ]; then
    fail "the VM starts a network service at boot" "$(ls /etc/runlevels/default | tr '\n' ' ')"
    finish
fi
first=$(printf '%s\n' "$nets" | head -n 1)
look "the VM's network services at boot: $(printf '%s ' $nets)"

# Take them out of `services` and put NetworkManager in; their packages stay.
for s in $nets; do
    sed -i "s/\"$s\", *//; s/, *\"$s\"//; s/\"$s\"//" bunny.toml
done
sed -i 's/^services = \[/services = ["NetworkManager", /' bunny.toml
if grep -q '"NetworkManager"' bunny.toml; then
    pass "the config asks for NetworkManager"
else
    fail "the config asks for NetworkManager" "no services line in bunny.toml"
fi

section "NetworkManager not installed: the old network stays"
b plan bunny.toml
refuse "no panic" "panicked at"
refuse "nothing stops starting at boot" "Stops starting at boot (NetworkManager handles the network)"
expect "$first is left alone" "· $first"

section "NetworkManager installed: the old network stops starting at boot"
printf '#!/sbin/openrc-run\ndescription="bunny test stand-in for NetworkManager"\nstart() {\n\treturn 0\n}\n' \
    | doas tee /etc/init.d/NetworkManager >/dev/null
doas chmod 755 /etc/init.d/NetworkManager
b plan bunny.toml
expect "the plan says so" "Stops starting at boot (NetworkManager handles the network):"
expect "and names $first" "  - $first"
expect "and that this connection stays" "this connection isn't cut"
expect "NetworkManager waits for a restart" "Network: NetworkManager takes over from"
refuse "$first isn't 'left alone' any more" "  · $first"
b diff bunny.toml
expect "diff says a switch stops it" "a switch stops it starting at boot"
b status bunny.toml
refuse "status doesn't call it 'not in your config' any more" "Also starting at boot, not in your config: $first"

section "Switching"
ANSWERS='y
y
y
y' b switch bunny.toml
refuse "no panic" "panicked at"
expect "the switch says it" "$first no longer starts at boot (NetworkManager takes over at the next restart)."
for s in $nets; do
    if [ -e "/etc/runlevels/default/$s" ]; then
        fail "$s is out of the boot list" "still in /etc/runlevels/default"
    else
        pass "$s is out of the boot list"
    fi
    if [ -e "/run/openrc/started/$s" ]; then
        pass "$s still runs until the next restart"
    else
        fail "$s still runs until the next restart" "not in /run/openrc/started"
    fi
done
if [ -e /etc/runlevels/default/NetworkManager ]; then
    pass "NetworkManager starts at boot"
else
    fail "NetworkManager starts at boot" "not in /etc/runlevels/default"
fi
if [ -e /run/openrc/started/NetworkManager ]; then
    fail "NetworkManager wasn't started now" "it's in /run/openrc/started"
else
    pass "NetworkManager wasn't started now"
fi

section "Nothing left to do"
b plan bunny.toml
refuse "the plan doesn't ask again" "Stops starting at boot (NetworkManager"
refuse "$first isn't listed as left alone" "  · $first"
b status bunny.toml
refuse "status is quiet about it" "not in your config: $first"

# Put the VM's network back as it was.
for s in $nets; do doas rc-update add "$s" default >/dev/null 2>&1; done
doas rc-update del NetworkManager default >/dev/null 2>&1
doas rm -f /etc/init.d/NetworkManager
finish
