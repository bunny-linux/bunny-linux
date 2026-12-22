#!/bin/sh
# Bunny Linux: undo a change from the boot menu.
#
# Runs before the system is mounted. First it checks the disk still has its
# system (@) and mends a cut-off undo if not (bunny_mend, at the end). Then
# it does nothing more unless the kernel command line has
# bunny.rollback=<generation> (only the boot menu's "undo" entry
# adds it). Then it does what `bunny rollback` does: saves the current system
# as a generation, moves it aside, and makes a copy of <generation> the new
# system. If any step fails, the current system is left (or put back) as it
# was and the boot continues normally.
#
# This file is sourced by dracut, so it must never call `exit`.

# shellcheck disable=SC1091  # provided by dracut inside the startup image
type getarg >/dev/null 2>&1 || . /lib/dracut-lib.sh

bunny_rollback() {
    bunny_target="$(getarg bunny.rollback=)"
    [ -n "$bunny_target" ] || return 0
    case "$bunny_target" in
        bunny-*) ;;
        *) warn "bunny: \"$bunny_target\" isn't a generation name; booting normally"; return 0 ;;
    esac
    case "$bunny_target" in
        */* | *..*) warn "bunny: \"$bunny_target\" isn't a generation name; booting normally"; return 0 ;;
    esac

    # shellcheck disable=SC2154  # $root is set by dracut ("block:/dev/...")
    bunny_dev="${root#block:}"
    bunny_top=/run/bunny-top
    mkdir -p "$bunny_top"
    if ! mount -t btrfs -o subvolid=5 "$bunny_dev" "$bunny_top"; then
        warn "bunny: couldn't open the disk to undo the change; booting normally"
        return 0
    fi

    if [ ! -d "$bunny_top/@snapshots/$bunny_target" ]; then
        warn "bunny: generation $bunny_target is gone; booting normally"
        umount "$bunny_top"
        return 0
    fi

    # Already undone to this generation (the entry was picked again, or GRUB
    # remembered it): nothing to do. Undoing twice would only add clutter.
    if [ -f "$bunny_top/@snapshots/bunny-state.toml" ] && \
        grep -q '^last = "rollback"' "$bunny_top/@snapshots/bunny-state.toml" && \
        grep -q "^to = \"$bunny_target\"" "$bunny_top/@snapshots/bunny-state.toml"; then
        info "bunny: this change was already undone; starting normally"
        umount "$bunny_top"
        return 0
    fi

    bunny_stamp="$(date -u +%Y%m%d-%H%M%S)"
    bunny_before="bunny-$bunny_stamp-before-rollback"
    info "bunny: undoing the change, going back to $bunny_target"

    if ! btrfs subvolume snapshot -r "$bunny_top/@" "$bunny_top/@snapshots/$bunny_before" >/dev/null; then
        warn "bunny: couldn't save the current system first, so nothing was undone"
        umount "$bunny_top"
        return 0
    fi
    # The restored copy is made first, under a temporary name, so the only
    # steps that touch @ are renames.
    if ! btrfs subvolume snapshot "$bunny_top/@snapshots/$bunny_target" "$bunny_top/@restoring-$bunny_stamp" >/dev/null; then
        warn "bunny: couldn't copy $bunny_target, so nothing was undone"
        umount "$bunny_top"
        return 0
    fi
    # One exchange, so the disk always has an @ (mv --exchange, coreutils
    # 9.5 and newer); then the old system gets its real name. An older mv
    # refuses --exchange without changing anything: then two renames, and
    # bunny_mend below puts things right if the power goes between them.
    bunny_said=$(mv --exchange -T "$bunny_top/@restoring-$bunny_stamp" "$bunny_top/@" 2>&1)
    bunny_exchanged=$?
    if [ "$bunny_exchanged" -ne 0 ]; then
        case "$bunny_said" in
            ""|*nrecognized*|*nvalid\ option*|*nknown\ option*|*ot\ supported*|*nvalid\ argument*) ;;
            *)
                # Not "this mv can't exchange": stop with nothing changed.
                btrfs subvolume delete "$bunny_top/@restoring-$bunny_stamp" >/dev/null 2>&1
                warn "bunny: couldn't swap in $bunny_target ($bunny_said), so nothing was undone"
                umount "$bunny_top"
                return 0
                ;;
        esac
    fi
    if [ "$bunny_exchanged" -eq 0 ]; then
        mv -T "$bunny_top/@restoring-$bunny_stamp" "$bunny_top/@replaced-$bunny_stamp" || \
            warn "bunny: the replaced system kept the name @restoring-$bunny_stamp; bunny clean removes it"
    else
        if ! mv -T "$bunny_top/@" "$bunny_top/@replaced-$bunny_stamp"; then
            btrfs subvolume delete "$bunny_top/@restoring-$bunny_stamp" >/dev/null 2>&1
            warn "bunny: couldn't move the current system aside, so nothing was undone"
            umount "$bunny_top"
            return 0
        fi
        if ! mv -T "$bunny_top/@restoring-$bunny_stamp" "$bunny_top/@"; then
            if mv -T "$bunny_top/@replaced-$bunny_stamp" "$bunny_top/@"; then
                btrfs subvolume delete "$bunny_top/@restoring-$bunny_stamp" >/dev/null 2>&1
                warn "bunny: couldn't restore $bunny_target; the current system was put back"
            else
                warn "bunny: couldn't restore $bunny_target or put the current system back."
                warn "bunny: it's safe in the subvolume @replaced-$bunny_stamp; rename it back to @ from a live USB"
            fi
            umount "$bunny_top"
            return 0
        fi
    fi

    # The config that matched that generation goes back too, so config and
    # system agree. Only a config under /etc (one in /home isn't rolled back).
    # The same goes for this computer's host file.
    bunny_applied="$bunny_top/@/var/lib/bunny/applied"
    # Before the very first switch there's no applied copy, only the config
    # as it was before `bunny add`/`remove` edited it (and no lock).
    bunny_source="$bunny_applied/bunny.toml"
    [ -f "$bunny_source" ] || bunny_source="$bunny_applied/before-first.toml"
    if [ -f "$bunny_applied/config-path" ] && [ -f "$bunny_source" ]; then
        read -r bunny_config < "$bunny_applied/config-path"
        case "$bunny_config" in
            *..*) ;;
            /etc/*.toml)
                # A config that's a link lives outside the system (like one
                # in /home): writing through it would change the real file.
                if [ ! -L "$bunny_top/@$bunny_config" ] && [ ! -L "$bunny_top/@${bunny_config%.toml}.lock" ]; then
                    cp "$bunny_source" "$bunny_top/@$bunny_config" || \
                        warn "bunny: couldn't put $bunny_config back as it was"
                    if [ -f "$bunny_applied/bunny.lock" ]; then
                        cp "$bunny_applied/bunny.lock" "$bunny_top/@${bunny_config%.toml}.lock" || true
                    fi
                fi
                ;;
        esac
    fi
    # This computer's host file (hosts/<name>.toml), as applied with it.
    if [ -f "$bunny_applied/host-path" ] && [ -f "$bunny_applied/host.toml" ]; then
        read -r bunny_host < "$bunny_applied/host-path"
        case "$bunny_host" in
            *..*) ;;
            /etc/*.toml)
                if [ -d "$bunny_top/@${bunny_host%/*}" ]; then
                    cp "$bunny_applied/host.toml" "$bunny_top/@$bunny_host" || \
                        warn "bunny: couldn't put $bunny_host back as it was"
                else
                    warn "bunny: couldn't put $bunny_host back (its folder is gone)"
                fi
                ;;
        esac
    fi

    # When /boot is its own partition this step can't reach it, so /boot
    # still has the newer kernel. Leave a note: on this first start, bunny
    # (the bunny-finish-undo service) puts that generation's kernel back.
    [ -d "$bunny_top/@/var/lib/bunny" ] || mkdir -p "$bunny_top/@/var/lib/bunny"
    printf '%s\n' "$bunny_target" > "$bunny_top/@/var/lib/bunny/boot-undo" || \
        warn "bunny: couldn't leave a note to put /boot's kernel back; bunny status will say so"

    # The restored system brings back its own, older boot menu, whose undo
    # entry would go one change further back. Remove it: there's no "last
    # change" to undo until the next switch. (Earlier versions has its own
    # markers and stays.) bunny.cfg is where it is now; custom.cfg is where
    # older versions of bunny put it.
    for bunny_cfg in "$bunny_top/@/boot/grub/bunny.cfg" "$bunny_top/@/boot/grub/custom.cfg"; do
        [ -f "$bunny_cfg" ] || continue
        bunny_skip=0
        : > "$bunny_cfg.bunny-new"
        while IFS= read -r bunny_line || [ -n "$bunny_line" ]; do
            case "$bunny_line" in
                "### BEGIN bunny: undo entry"*) bunny_skip=1; continue ;;
                "### END bunny") bunny_skip=0; continue ;;
            esac
            [ "$bunny_skip" = 1 ] || printf '%s\n' "$bunny_line" >> "$bunny_cfg.bunny-new"
        done < "$bunny_cfg"
        mv "$bunny_cfg.bunny-new" "$bunny_cfg" || rm -f "$bunny_cfg.bunny-new"
    done

    # Notes, so `bunny rollback list` can say what happened.
    printf 'kind = "rollback"\nsummary = ""\nto = "%s"\n' "$bunny_target" \
        > "$bunny_top/@snapshots/$bunny_before.toml"
    printf 'last = "rollback"\nat = "%s"\nto = "%s"\n' "$bunny_stamp" "$bunny_target" \
        > "$bunny_top/@snapshots/bunny-state.toml"

    # The renames only count once they're on the disk.
    btrfs filesystem sync "$bunny_top" >/dev/null 2>&1 || sync
    umount "$bunny_top"
    info "bunny: done; starting the restored system"
}

# On every start: a disk with no @ can't start. That only happens when the
# power went between the two renames of an undo made with an mv too old
# for --exchange (here or in `bunny rollback`): @ was moved aside, and the
# copy wasn't in its place yet. Nothing else had changed then (no notes,
# no config, no boot menu), so the system as it was is the right one to
# start: the newest @replaced-<time> goes back to @. The disk is opened
# read-only to look, and only written when something needs mending.
# Only when this start is meant to start @ (rootflags=subvol=@, as bunny
# installs it): a system that lives somewhere else (an imported layout, or
# an older @replaced- picked by hand) has nothing to mend, and a warning
# at every start would be wrong.
bunny_mend() {
    case ",$(getarg rootflags=)," in
        *,subvol=@,* | *,subvol=/@,*) ;;
        *) return 0 ;;
    esac
    # shellcheck disable=SC2154  # $root is set by dracut ("block:/dev/...")
    bunny_dev="${root#block:}"
    [ -n "$bunny_dev" ] || return 0
    bunny_top=/run/bunny-top
    mkdir -p "$bunny_top"
    mount -t btrfs -o ro,subvolid=5 "$bunny_dev" "$bunny_top" 2>/dev/null || return 0
    if [ -e "$bunny_top/@" ]; then
        umount "$bunny_top"
        return 0
    fi
    # The cut-off undo left a pair: @replaced-<time> (the system that was
    # running) and @restoring-<time> (the copy that never got in place),
    # with the same time. Put back the @replaced- of that pair; only with
    # no pair, the newest @replaced- (its time is when it was moved).
    bunny_newest=""
    for bunny_old in "$bunny_top"/@replaced-*; do
        [ -d "$bunny_old" ] && [ ! -L "$bunny_old" ] || continue
        bunny_newest="$bunny_old"
        [ -d "$bunny_top/@restoring-${bunny_old##*/@replaced-}" ] && bunny_paired="$bunny_old"
    done
    [ -n "${bunny_paired:-}" ] && bunny_newest="$bunny_paired"
    if [ -z "$bunny_newest" ]; then
        warn "bunny: the disk has no @ (the system) and no replaced system to put back"
        umount "$bunny_top"
        return 0
    fi
    if mount -o remount,rw "$bunny_top" && mv -T "$bunny_newest" "$bunny_top/@"; then
        btrfs filesystem sync "$bunny_top" >/dev/null 2>&1 || sync
        warn "bunny: an undo was cut off half-way; your system (${bunny_newest##*/}) is back as it was"
    else
        warn "bunny: an undo was cut off half-way, and ${bunny_newest##*/} couldn't be put back as @"
    fi
    umount "$bunny_top"
    return 0
}

bunny_mend
bunny_rollback
