#!/bin/sh
# bunny wifi says "Connected … and online" only once the computer has an
# address and a name looks up; otherwise it says which part is missing.
#
# The test VM has no Wi-Fi, so this makes some: the kernel's
# mac80211_hwsim module adds two pretend Wi-Fi radios that can hear each
# other. iwd (installed here if missing) runs a small access point on one
# ("BunnyTest", with its own address server) and bunny wifi joins it from
# the other.
#
# failure case: the access point gives addresses but no gateway; bunny wifi
# must say it got an address but has no way out to the internet.
#
# failure case: the access point hands out no addresses (iwd's address
# server off); bunny wifi must wait its 20 seconds, then say "⚠ Joined
# BunnyTest, but the router hasn't given this computer an address yet", and
# never "Connected".
#
# shellcheck disable=SC2154 # $out and $code come from lib.sh
# shellcheck disable=SC2024 # the output files are the test user's own, on purpose
. "$HOME/lib.sh"

NAME=BunnyTest
PASSWORD=bunnytest1

section "Two pretend Wi-Fi radios"
if ! doas modprobe mac80211_hwsim radios=2 2>"$HOME/hwsim.out"; then
    look "This VM's kernel has no mac80211_hwsim module, so there's no Wi-Fi to test with: $(cat "$HOME/hwsim.out")"
    finish
fi
sleep 2
radios=$(for d in /sys/class/net/*; do [ -e "$d/phy80211" ] && basename "$d"; done | sort)
station=$(printf '%s\n' "$radios" | sed -n 1p)
ap=$(printf '%s\n' "$radios" | sed -n 2p)
if [ -n "$station" ] && [ -n "$ap" ]; then
    pass "two radios: $station joins, $ap is the access point"
else
    fail "mac80211_hwsim made two Wi-Fi devices" "found: $radios"
    finish
fi

section "iwd"
if ! command -v iwctl >/dev/null 2>&1 && [ ! -x /usr/bin/iwctl ]; then
    if doas emerge --quiet --oneshot --getbinpkg net-wireless/iwd >"$HOME/iwd.out" 2>&1; then
        pass "iwd installed for the test"
    else
        look "Couldn't install iwd in this VM, so bunny wifi can't be tried: $(tail -n 5 "$HOME/iwd.out")"
        finish
    fi
fi

# Starts iwd with its address handling on or off ("true"/"false"): on, the
# access point runs an address server and the station asks it; off, neither.
start_iwd() {
    doas rc-service iwd stop >/dev/null 2>&1 || true
    doas pkill -x iwd >/dev/null 2>&1 || true
    sleep 1
    doas mkdir -p /etc/iwd /var/lib/iwd/ap
    printf '[General]\nEnableNetworkConfiguration=%s\n' "$1" | doas tee /etc/iwd/main.conf >/dev/null
    doas rm -f "/var/lib/iwd/$NAME.psk"
    doas rc-service iwd start >/dev/null 2>&1 || {
        doas sh -c '/usr/libexec/iwd >/var/log/iwd-test.log 2>&1 &'
    }
    sleep 3
}

# The access point: a WPA2 network named $NAME on the second radio.
start_ap() {
    if [ "$1" = with-addresses ]; then
        # Like a home router: addresses, and itself as the way out. (iwd's
        # access point gives no gateway unless told: the run of December 23.)
        printf '[Security]\nPassphrase=%s\n\n[IPv4]\nAddress=192.168.77.1\nGateway=192.168.77.1\n' "$PASSWORD"
    elif [ "$1" = no-way-out ]; then
        # Addresses, but no gateway: a network that only reaches itself.
        printf '[Security]\nPassphrase=%s\n\n[IPv4]\nAddress=192.168.77.1\n' "$PASSWORD"
    else
        printf '[Security]\nPassphrase=%s\n' "$PASSWORD"
    fi | doas tee "/var/lib/iwd/ap/$NAME.ap" >/dev/null
    doas iwctl device "$ap" set-property Mode ap >/dev/null 2>&1
    sleep 1
    if doas iwctl ap "$ap" start-profile "$NAME" >"$HOME/ap.out" 2>&1; then
        pass "the access point $NAME is up ($1)"
    else
        fail "the access point $NAME starts ($1)" "$(cat "$HOME/ap.out")"
        finish
    fi
    sleep 2
}

# What a person would look at if bunny's answer seems wrong.
show_network() {
    ip -brief addr show dev "$station" 2>&1 | sed 's/^/      | address: /'
    ip route 2>&1 | sed 's/^/      | route: /'
}

# Like expect, for a sentence bunny may wrap onto two lines (it wraps at
# 80 columns and indents the rest): the output's line breaks and indents
# are read as single spaces first.
expect_said() {
    if printf '%s' "$out" | tr '\n' ' ' | tr -s ' ' | grep -qF -- "$2"; then
        pass "$1"
    else
        fail "$1" "expected to see: $2"
        show
    fi
}

# Answers: network 1, don't show the password, the password.
join() {
    started=$(date +%s)
    ANSWERS="1
n
$PASSWORD" b wifi
    took=$(( $(date +%s) - started ))
}

section "A network that gives an address: connected, and online"
start_iwd true
start_ap with-addresses
join
expect "it joined" "Connecting to $NAME"
if printf '%s' "$out" | grep -qF "✓ Connected to $NAME, and online."; then
    pass "it says \"✓ Connected to $NAME, and online.\" (after $took seconds)"
else
    fail "it says \"✓ Connected to $NAME, and online.\"" "what it said instead:"
    show
    show_network
fi
status_is "it ends well" 0
if getent hosts distfiles.gentoo.org >/dev/null 2>&1; then
    pass "a name looks up right after, as it promised"
else
    fail "a name looks up right after"
fi
doas iwctl station "$station" disconnect >/dev/null 2>&1
doas iwctl ap "$ap" stop >/dev/null 2>&1

section "failure case: a network that gives an address but no way out"
start_iwd true
start_ap no-way-out
join
expect "it joined" "Connecting to $NAME"
expect_said "it says it got an address but no way out" "Joined $NAME and got an address, but the router gave no way out to the internet"
refuse "it doesn't say there's no address" "hasn't given this computer an address"
refuse "it never says Connected" "Connected to $NAME"
doas iwctl station "$station" disconnect >/dev/null 2>&1
doas iwctl ap "$ap" stop >/dev/null 2>&1

section "failure case: a network that gives no address"
start_iwd false
start_ap without-addresses
join
expect "it joined" "Connecting to $NAME"
expect "it says it's waiting, and for how long" "Waiting until this computer is online (up to 20 seconds)"
expect_said "it says what's missing" "Joined $NAME, but the router hasn't given this computer an address yet"
expect "it says what to try" "bunny wifi"
refuse "it never says Connected" "Connected to $NAME"
if [ "$took" -ge 20 ]; then
    pass "it waited its 20 seconds before saying so ($took seconds)"
else
    fail "it waited 20 seconds before giving up" "it took $took seconds"
    show_network
fi
look "The wait and the ⚠ line, as a person would read them:
$(printf '%s\n' "$out" | tail -n 6)"

section "Tidy up"
doas iwctl ap "$ap" stop >/dev/null 2>&1
doas rc-service iwd stop >/dev/null 2>&1 || doas pkill -x iwd >/dev/null 2>&1
doas rm -f /etc/iwd/main.conf "/var/lib/iwd/ap/$NAME.ap" "/var/lib/iwd/$NAME.psk"
doas modprobe -r mac80211_hwsim >/dev/null 2>&1
pass "the pretend radios are gone"
finish
