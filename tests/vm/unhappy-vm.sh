#!/bin/sh
# The unhappy paths on a real system (the outside reviews, December 14):
# cargo test covers them against fake roots (apply/tests/unhappy.rs); this
# runs them where emerge, btrfs and GRUB are real.
#   1. Ctrl+C in the middle of an install, then the same switch finishing it
#   2. A full disk while bunny writes Portage's settings
#   3. grub-install failing half-way after a GRUB update
# The VM is thrown away after the test, so nothing is tidied at the end.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"
config
snapshots() { doas ls /.snapshots 2>/dev/null | grep -c '^bunny-'; }
emerge_log_lines() { doas sh -c 'wc -l < /var/log/emerge.log' 2>/dev/null || echo 0; }

# ---------------------------------------------------------------------------
section "1. Ctrl+C while installing"
# Go is a big download, so there's time to press Ctrl+C. As in a terminal,
# the signal goes to bunny's whole process group (bunny, doas, emerge).
before=$(snapshots)
lines=$(emerge_log_lines)
printf 'y\ny\n' | setsid "$BUNNY" add --config bunny.toml dev-lang/go >/tmp/ctrlc.out 2>&1 &
started=""
i=0
while [ $i -lt 600 ]; do
    [ "$(emerge_log_lines)" -gt "$lines" ] && { started=1; break; }
    sleep 1
    i=$((i + 1))
done
pid=$(pgrep -o -f "add --config bunny.toml dev-lang/go" || true)
if [ -n "$started" ] && [ -n "$pid" ]; then
    pgid=$(ps -o pgid= -p "$pid" | tr -d ' ')
    sleep 2
    # emerge runs as root, so the group's signal is sent as root.
    doas kill -INT -- "-$pgid"
    pass "Ctrl+C was pressed once emerge had started"
else
    fail "Ctrl+C was pressed once emerge had started" "emerge didn't start within 10 minutes"
fi
i=0
while pgrep -f "add --config bunny.toml dev-lang/go" >/dev/null 2>&1 && [ $i -lt 120 ]; do
    sleep 1
    i=$((i + 1))
done
out=$(cat /tmp/ctrlc.out)
expect "bunny says it was stopped with Ctrl+C" "Stopped with Ctrl+C while installing."
expect "it offers to undo the whole attempt" "bunny rollback"
expect "it says how to finish the job" "picks up where this stopped"
refuse "it doesn't claim it finished" "✓ Installed"
if [ "$(snapshots)" -gt "$before" ]; then
    pass "the snapshot from before is kept"
else
    fail "the snapshot from before is kept" "snapshots: $before before, $(snapshots) now"
fi
grep -q '"dev-lang/go"' bunny.toml && pass "the config still lists Go" || fail "the config still lists Go"

section "1b. The same switch finishes the job"
ANSWERS=$(printf 'y\ny') b switch bunny.toml
status_is "the switch finishes" 0
command -v go >/dev/null 2>&1 && pass "Go is installed" || fail "Go is installed"

# ---------------------------------------------------------------------------
section "2. A full disk while writing Portage's settings"
# /etc/portage gets a small disk of its own (tmpfs) with what was there and
# a filler that takes the rest, so every write there gets "No space left".
make_before=$(md5sum /etc/portage/make.conf | cut -d' ' -f1)
use_before=$(doas sh -c 'cat /etc/portage/package.use/* 2>/dev/null' | md5sum | cut -d' ' -f1)
doas cp -a /etc/portage /tmp/portage-copy
size=$(($(doas du -sk /etc/portage | cut -f1) + 2048))
doas mount -t tmpfs -o "size=${size}k" tmpfs /etc/portage
doas cp -a /tmp/portage-copy/. /etc/portage/
doas dd if=/dev/zero of=/etc/portage/.filler bs=4k 2>/dev/null || true
if doas sh -c 'echo x > /etc/portage/.probe' 2>/dev/null; then
    fail "/etc/portage is full" "a test write still worked"
else
    pass "/etc/portage is full"
fi
# The config from bunny import may already set makeopts: change that line
# (a second one would be a TOML mistake, not a full disk).
old_makeopts=$(grep -m1 '^makeopts *=' bunny.toml || true)
if [ -n "$old_makeopts" ]; then
    sed -i 's/^makeopts *=.*/makeopts = "-j1 -l1"/' bunny.toml
else
    config_add build 'makeopts = "-j1 -l1"'
fi
ANSWERS=y b switch bunny.toml
failed_with_error "the switch stops"
expect "it says the disk is full" "the disk is full"
[ "$(md5sum /etc/portage/make.conf | cut -d' ' -f1)" = "$make_before" ] &&
    pass "make.conf is exactly as before" || fail "make.conf is exactly as before" "it changed"
[ "$(doas sh -c 'cat /etc/portage/package.use/* 2>/dev/null' | md5sum | cut -d' ' -f1)" = "$use_before" ] &&
    pass "package.use is exactly as before" || fail "package.use is exactly as before" "it changed"
half=$(doas find /etc/portage -name '*.bunny-new' 2>/dev/null)
[ -z "$half" ] && pass "no half-written files are left" || fail "no half-written files are left" "$half"
doas umount /etc/portage
if [ -n "$old_makeopts" ]; then
    sed -i "s|^makeopts = \"-j1 -l1\"\$|$old_makeopts|" bunny.toml
else
    sed -i '/^makeopts = "-j1 -l1"/d' bunny.toml
fi

# ---------------------------------------------------------------------------
section "3. grub-install fails half-way after a GRUB update"
# A GRUB rebuild (one USE flag off) makes bunny refresh the boot code. A
# stand-in grub-install half-writes the boot files and fails. Replacing
# GRUB can take the stand-in away (the old package owned that path), so a
# Portage hook puts it back right after the rebuild, before bunny runs it.
# The EFI partition can be at /boot/efi, /efi or /boot (as bunny looks).
efi_dirs=""
for d in /boot/efi /efi /boot; do
    [ -d "$d" ] && efi_dirs="$efi_dirs $d"
done
# shellcheck disable=SC2086 # one word per folder
efi_files=$(doas find $efi_dirs -ipath '*/EFI/*' \( -iname 'grubx64.efi' -o -iname 'BOOTX64.EFI' \) 2>/dev/null | sort -u)
if [ -z "$efi_files" ]; then
    look "No GRUB boot files under$efi_dirs in this VM, so the GRUB case was skipped"
    finish
fi
sums() { printf '%s\n' "$efi_files" | while IFS= read -r f; do doas md5sum "$f"; done; }
sums_before=$(sums)
gi=$(doas sh -c 'command -v grub-install' 2>/dev/null)
gi=${gi:-/usr/sbin/grub-install}
standin=/usr/local/sbin/grub-install-test-standin
doas rm -f /tmp/grub-standin-ran
doas mkdir -p /usr/local/sbin /etc/portage/env/sys-boot
doas mv "$gi" "$gi.real"
doas tee "$standin" >/dev/null <<'WRAP'
#!/bin/sh
# Test stand-in: stops half-way, as a real grub-install can.
touch /tmp/grub-standin-ran
find /boot/efi /efi /boot -ipath '*/EFI/*' \( -iname 'grubx64.efi' -o -iname 'BOOTX64.EFI' \) 2>/dev/null | sort -u | while IFS= read -r f; do
    printf 'half-written' > "$f"
done
echo "grub-install: error: (test) stopped half-way" >&2
exit 1
WRAP
doas chmod 755 "$standin"
doas cp "$standin" "$gi"
# Portage's per-package hook: after GRUB is rebuilt, the stand-in again.
printf 'post_pkg_postinst() {\n\tcp -f %s %s && chmod 755 %s\n}\n' "$standin" "$gi" "$gi" |
    doas tee /etc/portage/env/sys-boot/grub >/dev/null
printf '\n[pkg."sys-boot/grub"]\nuse = ["-themes"]\n' >>bunny.toml
ANSWERS=$(printf 'y\ny') b switch bunny.toml
if [ -e /tmp/grub-standin-ran ]; then
    pass "bunny ran grub-install (the stand-in)"
else
    fail "bunny ran grub-install (the stand-in)" "it didn't run, so the checks below prove nothing"
fi
expect "it says the old boot code was put back" "put the old boot code back"
[ "$(sums)" = "$sums_before" ] && pass "the boot files are exactly as before" ||
    fail "the boot files are exactly as before" "$(sums)"
show
look "The boot files are the old ones, so the VM still starts: restart it once by hand to see GRUB come up"
finish
