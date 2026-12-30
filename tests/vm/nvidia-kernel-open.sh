#!/bin/sh
# NVIDIA: `bunny hardware` and the Guide no longer ask for the kernel-open
# flag, and an older card is told to stay on driver 580. No NVIDIA card is
# needed: a stand-in for lspci names one. The Guide's steps are checked
# against the test VM's copy of Gentoo's repository. Nothing is installed.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

name=x11-drivers/nvidia-drivers
mask=/etc/portage/package.mask/nvidia-older-card

# bunny asks `lspci -nn`; this one answers with the card in $1.
mkdir -p "$HOME/fake"
PATH="$HOME/fake:$PATH"
export PATH
card() {
    printf '#!/bin/sh\necho "01:00.0 VGA compatible controller [0300]: NVIDIA Corporation %s (rev a1)"\n' "$1" \
        > "$HOME/fake/lspci"
    chmod +x "$HOME/fake/lspci"
    b hardware
    status_is "bunny hardware works" 0
    expect "it sees the $1" "$1"
}

section "A newer card: no flag to add"
card "GB206M [GeForce RTX 5060] [10de:2d19]"
expect "it names the driver" "$name"
refuse "it doesn't ask for kernel-open" "kernel-open"
refuse "it doesn't send this card to an older driver" "580"

section "A GTX 1080 Ti: stay on 580"
card "GP102 [GeForce GTX 1080 Ti] [10de:1b06]"
expect "it says which driver is the last" "Version 580 is the last one"
refuse "it doesn't ask for kernel-open" "kernel-open"

section "A GTX 780: too old"
card "GK110 [GeForce GTX 780] [10de:1004]"
expect "it says so" "this card is too old"
rm -rf "$HOME/fake"

section "What Gentoo has"
cache=/var/db/repos/gentoo/metadata/md5-cache/x11-drivers
if ! ls "$cache"/nvidia-drivers-580* >/dev/null 2>&1; then
    fail "Gentoo still has driver 580" "the Guide's steps for older cards need another answer now"
    finish
fi
pass "Gentoo still has driver 580"
for file in "$cache"/nvidia-drivers-*; do
    version=${file##*/nvidia-drivers-}
    [ "${version%%.*}" -ge 595 ] || continue
    if grep '^IUSE=' "$file" | grep -qw 'kernel-open'; then
        fail "$version doesn't have the kernel-open flag" "the Guide says 595 and newer don't"
    else
        pass "$version doesn't have the kernel-open flag"
    fi
done

# The Guide's own check: the version Gentoo would install.
chosen() {
    out=$(ACCEPT_LICENSE='*' portageq best_visible / "$name" 2>&1)
}

section "Without the Guide's step, an older card gets a driver that's too new"
chosen
version=${out#"$name"-}
if [ "${version%%.*}" -ge 590 ] 2>/dev/null; then
    pass "Gentoo picks a driver newer than 580 ($version)"
else
    fail "Gentoo picks a driver newer than 580" "if it picks 580 by itself, nobody needs the step"
    show
fi

section "With it, 580"
doas mkdir -p /etc/portage/package.mask
echo ">=$name-590" | doas tee "$mask" >/dev/null
chosen
expect "Gentoo picks 580" "$name-580"

section "bunny leaves that file alone, and its plan works with it"
config
sed -i "0,/^packages = \[/s||packages = [\"$name\", |" bunny.toml
printf '\n[pkg."%s"]\nlicense = ["NVIDIA-r2"]\n' "$name" >> bunny.toml
b plan bunny.toml
status_is "the plan works" 0
expect "the driver is in it" "$name"
expect "bunny adds dist-kernel by itself" "dist-kernel"
if [ -f "$mask" ]; then pass "the file is still there"; else fail "the file is still there"; fi

doas rm -f "$mask"
finish
