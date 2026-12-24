#!/bin/sh
# needs: spare-disk
# needs: file tests/vm/helpers/grub-start.sh
# needs: file tests/vm/install-licences-prebuilt.sh
# Group 3 of the failures on main (December 24): the system
# install-licences-prebuilt installs never answered SSH, and its serial port
# showed only the firmware (an old Boot0007, then the disk's fallback copy).
# First the helpers that make such a start visible are checked on made-up
# input (the failure case too); then install-licences-prebuilt.sh runs as
# it is, now with those helpers, and the runner starts what it installed,
# so this PR's own run shows how far that start gets.
# shellcheck disable=SC2154,SC2034 # $failed is lib.sh's; its finish reads it
. "$HOME/lib.sh"
. "$HOME/grub-start.sh"

section "Which boot entry the firmware will start (made-up efibootmgr output)"
entries='BootCurrent: 0002
BootOrder: 0007,0008,0002
Boot0002* UEFI Misc Device	PciRoot(0x0)/Pci(0x4,0x0)
Boot0007* Bunny Linux	HD(1,GPT,8fba602a-36e0-475f-a1e7-5993161e157c,0x800,0x400000)/File(\EFI\Bunny Linux\grubx64.efi)
Boot0008* Bunny Linux	HD(1,GPT,11111111-2222-3333-4444-555555555555,0x800,0x400000)/File(\EFI\Bunny Linux\grubx64.efi)'
said=$(boot_entries_verdict "$entries" 11111111-2222-3333-4444-555555555555)
case "$said" in *"own boot entry (Boot0008) is there, but Boot0007 comes first"*) pass "it finds the install's own entry behind an old one" ;;
    *) fail "it finds the install's own entry behind an old one" "$said" ;; esac
case "$said" in *"another disk"*": Boot0007") pass "it names the old entry that points at another disk" ;;
    *) fail "it names the old entry that points at another disk" "$said" ;; esac
# failure case: the install wrote no entry for its disk, and an old one
# comes first (what the runner's firmware did on December 23 and 24).
said=$(boot_entries_verdict "$entries" 99999999-aaaa-bbbb-cccc-dddddddddddd)
case "$said" in *"No boot entry points at the new disk's EFI partition"*) pass "it says when no entry points at the new disk" ;;
    *) fail "it says when no entry points at the new disk" "$said" ;; esac
said=$(boot_entries_verdict "$entries" "")
case "$said" in *"no PARTUUID"*) pass "it says when the partition can't be told" ;;
    *) fail "it says when the partition can't be told" "$said" ;; esac

section "GRUB and the kernel write to the serial port (made-up grub.cfg)"
cfg="$HOME/grub-test.cfg"
cat > "$cfg" <<'CFG'
if loadfont $font ; then
  terminal_output gfxterm
fi
menuentry 'Bunny Linux' --class gentoo {
	linux	/vmlinuz-1.2.3-gentoo-dist root=UUID=x ro rootflags=subvol=@ quiet
	initrd	/initramfs-1.2.3-gentoo-dist.img
}
CFG
n=$(grub_cfg_to_serial "$cfg")
[ "$n" = 1 ] && pass "the kernel line gets console=ttyS0" || fail "the kernel line gets console=ttyS0" "$(cat "$cfg")"
grep -q 'root=UUID=x ro rootflags=subvol=@ quiet loglevel=6 console=tty0 console=ttyS0,115200$' "$cfg" \
    && pass "what it starts stays as it was" || fail "what it starts stays as it was" "$(grep linux "$cfg")"
grep -A1 'terminal_output --append serial' "$cfg" | grep -q "^menuentry 'Bunny Linux'" \
    && pass "GRUB's menu also goes to the serial port, after the screen's output is chosen" \
    || fail "GRUB's menu also goes to the serial port" "$(cat "$cfg")"
grep -q 'echo "bunny test: GRUB is starting /vmlinuz-1.2.3-gentoo-dist"' "$cfg" \
    && pass "GRUB says which kernel it starts" || fail "GRUB says which kernel it starts" "$(cat "$cfg")"
# failure case: a menu with no kernel lines is left alone, and says 0.
rm -f "$cfg"
printf 'set timeout=5\n' > "$cfg"
n=$(grub_cfg_to_serial "$cfg")
[ "$n" = 0 ] && [ "$(cat "$cfg")" = "set timeout=5" ] \
    && pass "a menu with no kernel lines is left as it was (0 lines)" \
    || fail "a menu with no kernel lines is left as it was" "said $n: $(cat "$cfg")"
rm -f "$cfg"

section "The install, as install-licences-prebuilt.sh does it"
sh "$HOME/install-licences-prebuilt.sh" || failed=1
finish
