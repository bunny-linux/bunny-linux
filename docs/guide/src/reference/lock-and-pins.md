# The lockfile and version pins

## What's in bunny.lock

`bunny.lock` sits next to your config (`bunny.toml` → `bunny.lock`). bunny
writes it; don't edit it by hand.

```toml
version = 1

[repos.gentoo]
timestamp = "Mon, 16 Nov 2026 22:15:00 +0000"

[packages]
"app-misc/tmux" = "3.6a"
"dev-lang/python:3.12" = "3.12.8_p1"
"dev-lang/python:3.13" = "3.13.2"
"sys-libs/glibc" = "2.42-r1"

[use]
"app-misc/tmux" = "utempter"
"dev-lang/python:3.12" = "ensurepip gdbm ncurses readline sqlite ssl"
"dev-lang/python:3.13" = "ensurepip gdbm ncurses readline sqlite ssl"
"sys-libs/glibc" = "multiarch ssp"
```

- **`[repos]`**: each package repository and the snapshot it was at: the git
  commit (git-synced repositories) or the sync time (rsync/webrsync).
- **`[packages]`**: the exact version of **every** installed package, not just
  the ones in your config. Packages installed in several
  [slots](../glossary.md#slot) are listed per slot.
- **`[use]`**: the [USE flags](../tasks/use-flags.md) each package was really
  built with: the ones that are on, wherever they came from (your config, the
  host file, Gentoo's profile or the package itself). `""` means it has flags
  and all are off. A package that isn't listed has no flags.

The versions are **held**: bunny doesn't let them move until `bunny update`.
The flags are only **noted**. Your config, the host file and Gentoo's profile
decide them, so to change a flag, change it there.

### Same versions, other flags

Two computers can have the same version of everything and still differ,
because their packages were built with other flags. `bunny diff` lists those:

```
Same versions, built with other USE flags (bunny.lock)
  app-misc/tmux
    system only   utempter
    lock only     systemd
  bunny.lock notes these flags, it doesn't hold them: your config, this
  computer's host file and Gentoo's profile decide them. The next `bunny switch`
  (or `bunny lock`) notes the ones this system has.
```

`system only` is on in the package installed here and not in the lock's;
`lock only` is the other way round. `bunny plan` shows the first five.

- **On the computer the lock came from,** this means a package was built again
  outside bunny (`USE="…" emerge …`).
- **On another computer,** it's often right: another graphics card or
  processor in its host file (`video_cards_…`, `cpu_flags_x86_…`). Anything
  else on the list is a setting only one of the two has.

> **If you see this:** "bunny.lock doesn't note USE flags yet (an older bunny
> wrote it), so they weren't compared." Your lock is from bunny 0.3.0 or
> older. Nothing is wrong: the next `bunny switch` adds the flags.

What the lock doesn't say yet is whether a package was compiled on the
computer or downloaded ready-made.

## How the lock holds your system in place: pins

bunny turns the lock into **pins**: one Portage mask per package that forbids
anything *newer* than the locked version. They live in one file:

```
/etc/portage/package.mask/zz-bunny-lock
```

```
>app-misc/tmux-3.6a
>dev-lang/python-3.12.8_p1:3.12
```

So emerge can't move past the lock, and if a package somehow became newer, the
next switch puts it back.

A pin covers every slot of a package that has only one slot installed: with
lld 22 installed, `>llvm-core/lld-22.1.3` also holds back lld 23. That's on
purpose (a newer slot is still something newer than what you have), but a
program you add can pick a newer slot by itself, like Firefox picking LLVM
23 with its `llvm_slot_23` flag.

### When a switch needs something the lock holds back

emerge then says every version it could use is masked, and names the pin
file (`/etc/portage/package.mask/zz-bunny-lock:`). bunny recognises that
(it never calls it "Gentoo blocked it on purpose") and asks:

1. **Keep what you have.** Offered when the program that wants the newer
   slot has a `*_slot_*` or `*_single_target_*` flag for the one you have:
   bunny writes `use = ["llvm_slot_22", "-llvm_slot_23"]` into its `[pkg]`
   section. The flags come from the repository's metadata cache
   (`metadata/md5-cache`); a repository without one gets only options 2
   and 3.
2. **Let it in for this switch.** The pins are written again with that one
   package pinned in the slot you have only (`>llvm-core/lld-22.1.3:22`),
   so the new slot installs beside it. If the newer version is in the same
   slot, or the package has several slots installed, its pin is left out
   for this switch. After the switch the lock is written from what's
   installed and every package is pinned again as usual.
3. **Stop.** Nothing changes.

**Several at once are one question.** emerge stops at the first package it
can't have. So bunny writes the pins again without the ones found so far,
asks emerge what it would do then (`--pretend`, which installs nothing), and
repeats that until nothing more is held back. Then it puts the pins back as
they were and asks you about the whole list. Ctrl+C while it's looking puts
them back too. Letting them in doesn't show the plan or ask "Apply these
changes?" a second time, unless the plan is no longer the one you said yes
to. If you then say no to the install list, the pins go back as well.

Enter picks 1 when it's offered, otherwise 3: nothing new comes in unless
you say so. With `--yes`, bunny doesn't ask: it stops, changes nothing, and
prints the `[pkg]` lines for option 1. If the package was already let in
and emerge still can't use it, bunny stops instead of asking again.

`bunny explain` on such a message says the same in a few lines, without
the question.

## When the lock changes

| Command | Effect on the lock |
|---|---|
| `bunny switch` / `add` / `remove` | Locked packages stay put (unless you let one in, see above). The USE flags are noted as they are after the switch. New packages are added to the lock, removed ones taken out. A switch with nothing else to do still records packages installed outside bunny (like bunny itself from the overlay), as long as nothing locked has moved. Afterwards it says how many went in and out (`Updated /etc/bunny/bunny.lock: + 140 packages, - 2`); add `--verbose` to list each one (`bunny update` always lists them). |
| `bunny update` | Removes the pins, updates everything, then writes the new versions and pins. If the update fails, the old pins are put back. |
| `bunny lock` | Accepts the system as it is right now. |
| `bunny plan` | Doesn't change it; shows differences. |

## Same recipe, not bit-for-bit

The same lock gives the **same versions, USE flags and settings** on every
machine. If packages are compiled locally, the binaries can still differ
slightly (build times, CPU optimisations). NixOS goes further and makes builds
identical; bunny aims for "same recipe", which is what matters day to day.

## Limits

- Gentoo removes old versions from its tree after a while. A lock that asks for
  a version that's gone can't be installed on a new machine; `bunny update`
  moves past it.
- A locked version that has a security problem stays installed until you run
  `bunny update`. Update regularly.

*Last checked with bunny 0.3.0 (a build of `main` with USE flags in the lock).*
