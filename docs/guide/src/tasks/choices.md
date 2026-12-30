# Choices Bunny makes for you, and how to change them

*For anyone who knows Gentoo's Handbook (or is reading it) and wants to
know what Bunny Linux picked at each step, and what they can still change.
Before this: [What to do first](../start/after-installing.md). After this:
[Check that everything is in order](status.md).*

**What you'll have at the end:** for every choice Gentoo's
[Handbook](https://wiki.gentoo.org/wiki/Handbook:AMD64) lets you make
during an install, what Bunny Linux picked for you, and whether you can
change it, with the page or the recipe that does it, or a plain "not yet".

Each table below is one step of the Handbook, in the Handbook's order. The
last column says how to change it:

- **✓** a setting in `bunny.toml` does it; the link goes to its page.
- **At install** you chose it when you installed (a question, or an option
  of `bunny install`); it can't change afterwards without installing again.
- **By hand** bunny has no setting for it yet; the recipe is
  [further down this page](#changing-what-has-no-setting-yet).
- **Not yet** or **not possible**: said plainly, so you don't spend a week
  looking for it.

Every command on this page runs **on your installed Bunny system**, in a
terminal, as your user; the ones that change the system start with
`sudo` (or `doas`, if you [switched to it](admin-rights.md)).

> **Why so many things are already decided.** Gentoo asks you everything,
> which is great once you know the answers and hard the first time. Bunny
> Linux answers for you with choices that work on most computers, and puts
> the ones you'll want to change into one file. Nothing here is hidden:
> every choice is a normal Gentoo setting you can look at.

## 1. The disk (Handbook: "Preparing the disks")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Partition table: GPT or MBR | GPT | Not possible: Bunny Linux only makes GPT disks. |
| Firmware: UEFI or BIOS (legacy) | UEFI | Not possible: the install stops, and says how to fix it, if the USB started in BIOS mode. |
| Filesystem: ext4, xfs, btrfs, f2fs, ZFS… | btrfs, with [subvolumes](../reference/disk-layout.md) (undo needs them) | At install, by partitioning yourself ([`--mounted`](../reference/install.md#installing-onto-your-own-partitions)): ext4, xfs and f2fs work, without undo. ZFS: not possible. |
| Encryption | The whole system encrypted (LUKS2), asked; yes is the recommended answer | At install (`--no-encrypt`). Not afterwards. |
| LVM, software RAID | None | Not yet: bunny doesn't make them. Installing onto them with `--mounted` isn't tested. |
| Size of the EFI partition | 2 GB | At install (`--efi-size`). |
| `/home` on a second disk | Same disk as the system | At install (`--home-disk`). |

**Check yours:**

```sh
lsblk -f
```

Your disk shows a `vfat` partition (mounted at `/boot`) and a
`crypto_LUKS` one (or `btrfs` without encryption) holding the rest.

## 2. Swap (Handbook: "Preparing the disks")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| A swap partition, a swap file, zram, or none | zram: swap compressed in memory, as big as your memory up to 8 GB | At install: `--swap <size>` adds a swap file on disk, `--hibernate` one big enough to hibernate, `--no-zram` leaves zram out. Afterwards: by hand, not in `bunny.toml` yet. |

**Check yours:**

```sh
swapon --show
```

A line starting `/dev/zram0` is zram; `/swap/swapfile` is a swap file.

## 3. The base system (Handbook: "Installing the stage file")

Gentoo starts every install from a *stage file*: a small ready-made system
that decides a few things for good.

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Init system: OpenRC or systemd | OpenRC | Not possible: systemd may come later, as a choice at install. |
| 32-bit support (multilib) or none (no-multilib) | multilib (Steam and Wine need it) | Not possible after the install. no-multilib is planned, as an install choice. |
| C library: glibc or musl | glibc | Not possible: musl is planned. |
| Core tools: GNU or BusyBox | GNU | Not possible. |
| Device manager: udev, eudev or mdev | Gentoo's udev | Not possible: eudev and mdev aren't supported. |
| Hardened, SELinux, LLVM | None | Not yet: hardened and SELinux are planned; LLVM stages aren't offered. |

**Check yours:**

```sh
eselect profile show
```

It prints a profile ending in `default/linux/amd64/23.0` (or
`…/23.0/desktop`): plain amd64, glibc, OpenRC and multilib. A profile name
with `systemd`, `musl`, `hardened` or `no-multilib` in it would say
otherwise.

## 4. The profile and make.conf (Handbook: "Configuring Portage", "Installing the stage file")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Profile: plain, desktop, plasma, gnome, hardened… | plain (`profile = "minimal"`) | ✓ `"minimal"` or `"desktop"`: [`[system] profile`](../reference/config.md#system). Any other profile: not yet (bunny leaves it alone, with a note). |
| Compiler options (`COMMON_FLAGS`), compile jobs (`MAKEOPTS`), global USE flags, languages (`L10N`), Portage's `FEATURES` | Gentoo's defaults (`-O2 -pipe`) | ✓ [`[build]`](../reference/config.md#build): [How programs are built](compiling.md). |
| Graphics cards (`VIDEO_CARDS`) and CPU features (`CPU_FLAGS_X86`) | Not set (Gentoo's defaults) | ✓ [`[hardware]`](../reference/config.md#hardware): [Set up your graphics card](graphics-card.md), [CPU features](cpu-features.md). |
| `LINGUAS`, Python and Lua versions | Gentoo's defaults | By hand, in `/etc/portage/make.conf` as on Gentoo: bunny leaves those lines alone. |

**Check yours:**

```sh
bunny diff
```

Lists what in your config isn't on the system yet. "No differences" means
the profile and make.conf match your config.

## 5. Where software comes from (Handbook: "Configuring Portage")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Mirrors (download servers) | Gentoo's own address, which works everywhere | By hand: [Pick faster download servers](mirrors.md). |
| Prebuilt packages or compiling everything | Prebuilt, from Gentoo's binary host, signatures checked; compiled only when your settings differ from Gentoo's | ✓ At install ("compile everything", `--compile-all`), then [`[build] features`](../reference/config.md#build); one package: [`[pkg] prebuilt = false`](../reference/config.md#pkgcategoryname). |
| Licences (`ACCEPT_LICENSE`) | Free software and firmware (`@FREE @BINARY-REDISTRIBUTABLE`), asked at install | ✓ [`[system] licenses`](../reference/config.md#system): [Licences](licences.md). |
| More repositories (GURU, overlays) | Bunny Linux's own (`bunny`), for `bunny-release` | ✓ [Add a repository](repositories.md). |

## 6. Time zone, language and keyboard (Handbook: "Configuring Portage", "Configuring the system")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Time zone | Asked at install (UTC on Enter) | By hand: [recipe](#change-the-time-zone). |
| Language of the system (the locale) | Always US English, `en_US.UTF-8`; not asked yet | By hand: [recipe](#change-the-language-the-locale). A setting, and an install question, are planned. |
| Keyboard layout on the text console | Asked at install (`us` on Enter) | By hand: [recipe](#change-the-keyboard-layout). Desktops set their own. |
| Languages packages install translations for (`L10N`) | Not set | ✓ [`[build] languages`](../reference/config.md#build). |

**Check yours:**

```sh
date; locale | head -n 1; grep '^keymap' /etc/conf.d/keymaps
```

The time in your time zone, `LANG=en_US.utf8` (or yours), and your
keyboard layout.

## 7. Firmware, microcode and the kernel (Handbook: "Configuring the Linux kernel")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| Firmware (`linux-firmware`) | Installed, in your host file, unless you accepted free software only | ✓ It's a line in your host file's `packages`. |
| Processor updates (microcode) | Intel: `intel-microcode`, added by bunny. AMD: inside `linux-firmware` | ✓ [`[hardware] microcode`](../reference/config.md#hardware): [Your processor's updates](hardware.md#your-processors-updates-microcode). |
| Kernel: ready-made, Gentoo's compiled one, or your own | `gentoo-kernel-bin`, ready-made (`gentoo-kernel`, compiled here, with "compile everything") | ✓ [The kernel](kernel.md#compiling-your-own): compiled, with your own pieces or a whole configuration of your own. `gentoo-sources` with `make menuconfig` works, but bunny doesn't manage that kernel. |
| Startup image (initramfs): dracut, ugrd, none | dracut | Not yet: ugrd is planned. |

**Check yours:**

```sh
uname -r; ls /boot
```

A kernel version with `-gentoo-dist` in it is Gentoo's distribution kernel
(`-gentoo-dist-bin` for the ready-made one); `/boot` holds it and its startup image (`initramfs-…`).

## 8. System tools (Handbook: "Installing system tools")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| System logger: sysklogd, syslog-ng, metalog | sysklogd | ✓ [recipe](#a-different-system-logger) (two lines in `bunny.toml`). |
| Cron (jobs at set times): cronie, dcron, fcron, bcron | None | ✓ [recipe](#cron-jobs-at-set-times). |
| Time sync: chrony, ntpd, openntpd | None (`chrony` is in the starter `bunny.toml` as a commented-out example) | ✓ [recipe](#keep-the-clock-right-time-sync). |
| File indexing (`locate`) | None | ✓ [recipe](#find-files-by-name-file-indexing). |
| Shell completion (Tab finishes commands' options) | Not added by bunny | ✓ [recipe](#tab-completion-for-commands). |
| Remote login (SSH server) | Off, unless you installed with `--ssh` | ✓ [Start a program at boot](services.md#start-one-at-boot) (`sshd`). |
| Admin rights: sudo or doas | sudo, for the `wheel` group | ✓ [`[security]`](../reference/config.md#security): [Admin rights](admin-rights.md). |
| Firewall | None | ✓ [Turn on the firewall](firewall.md). |

## 9. The network (Handbook: "Configuring the system", "Installing system tools")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| How it connects: netifrc, dhcpcd, NetworkManager | dhcpcd for cables, iwd for Wi-Fi | ✓ [Move the network to NetworkManager](networkmanager.md). netifrc (Gentoo's own network scripts): by hand, not tested on Bunny Linux. |
| A fixed IP address | Asked from your router (DHCP) | By hand: [recipe](#a-fixed-ip-address). |
| The computer's name | Asked at install | By hand, both together and before the next switch: `hostname=` in `/etc/conf.d/hostname` (OpenRC's place for it), and the host file's name, `/etc/bunny/hosts/<old name>.toml` to `<new name>.toml` (bunny finds this computer's host file by its name). |

## 10. The boot menu (Handbook: "Configuring the bootloader")

| Gentoo lets you choose | Bunny picks | Change it? |
|---|---|---|
| GRUB, Limine, systemd-boot, EFI stub | GRUB | At install: `--loader limine` ([Limine](../reference/install.md#limine)). systemd-boot and EFI stub: not yet. bunny doesn't move an installed system from one menu to another. |
| Secure Boot | Off | ✓ [Secure Boot](secure-boot.md), with GRUB (Limine: not yet). |
| Undo entries in the menu | On, after every change | ✓ [`[boot] undo_entry`](../reference/config.md#boot). |

## 11. After the Handbook: the desktop

The Handbook stops at a text login. These are the next choices.

| You can choose | Bunny picks | Change it? |
|---|---|---|
| A desktop | None | ✓ [KDE Plasma](../desktops/plasma.md), [Hyprland](../desktops/hyprland.md), [Mango](../desktops/mango.md), [Sway](../desktops/sway.md). |
| [How the desktop starts](../desktops/how-it-starts.md): a text login, greetd, SDDM, auto-login | A text login. `[desktop] wayland = true` adds what a Wayland desktop needs (elogind for the screen and keyboard, D-Bus) | ✓ Start it after logging in, or on its own at login on the first console (each desktop's page). SDDM comes with Plasma. greetd: by hand ([a login screen with greetd](../start/after-installing.md#a-login-screen-optional)). Auto-login: not yet. |
| Sound: PipeWire, PulseAudio, ALSA only | None | ✓ [Sound](sound.md) (PipeWire). ALSA only, or PulseAudio: by hand. |
| Power management on laptops (power-profiles-daemon, TLP) | None set up | Not yet: planned. Your desktop's own power settings (screen off, sleep) still work. |

## What isn't possible

Said in one place, so nobody looks for it: **systemd**, **musl**, a
**BusyBox** userland, **eudev** or **mdev**, **MBR/BIOS** booting, and
**ZFS** aren't possible on Bunny Linux today. Some are planned (systemd,
musl, no-multilib); none can be switched on in an installed system.

## Changing what has no setting yet

These are done by hand, the Gentoo way, or with a few lines in
`bunny.toml` that aren't a setting of their own.

> **Warning:** a change by hand isn't in your config. Two things follow:
> undo to a generation from **before** the change takes it away (see
> [Undo a change](undo.md)), and setting up another computer from your
> config doesn't bring it. Plain files under `/etc` can come with your
> config through [`[files]`](files.md) (like `/etc/conf.d/keymaps`).

### Change the time zone

On your Bunny system, in a terminal. Find your zone's name first (an area,
a slash, a city, like `America/Toronto` or `Europe/Paris`):

```sh
ls /usr/share/zoneinfo/
```

Then put yours where `<Area/City>` is, in both lines:

```sh
sudo ln -sf /usr/share/zoneinfo/<Area/City> /etc/localtime
echo "<Area/City>" | sudo tee /etc/timezone
```

What they do: the link `/etc/localtime` is what the system reads; Gentoo
keeps the name in `/etc/timezone` too. The `timezone` line in your host
file's `[machine]` section is only a record of what the install chose,
and nothing reads it back.

**Check it worked:**

```sh
date
```

shows your local time, with your zone's short name (like `EST`).

### Change the language (the locale)

The *locale* is the language and format (dates, numbers) programs use.
Bunny Linux installs `en_US.UTF-8` only. On your Bunny system, put your
locale where `<locale>` is, like `fr_CA.UTF-8` or `de_DE.UTF-8` (the list
of names is in `/usr/share/i18n/SUPPORTED`):

```sh
echo "<locale> UTF-8" | sudo tee -a /etc/locale.gen
sudo locale-gen
eselect locale list
```

`locale-gen` builds it (a few seconds). The list should show it, like
`[4]   fr_CA.UTF-8`. Choose it by that name, exactly as the list writes it,
then reload the settings:

```sh
sudo eselect locale set <locale as the list shows it>
sudo env-update
cat /etc/env.d/02locale
```

The last line should show `LANG="` and your locale: that's the system's
setting, which every new login reads.

Log out and in again for it to apply everywhere.

**Check it worked:**

```sh
locale | head -n 1
```

prints `LANG=` and your locale (like `LANG=fr_CA.UTF-8`).

> **If you see this:** `locale` still prints the old language although
> `eselect locale show` names the new one. A language set before you log
> in wins over the system's: usually your other computer's, sent along
> when you log in over SSH. The system's own setting is in
> `/etc/env.d/02locale`. Log in at the computer itself to see it, or set
> it for that session with `export LANG=<locale>`.

### Change the keyboard layout

For the text console (desktops have their own setting). On your Bunny
system, put your layout where `<layout>` is, like `uk`, `de` or `fr`:

```sh
sudo sed -i 's/^keymap=.*/keymap="<layout>"/' /etc/conf.d/keymaps
sudo rc-service keymaps restart
```

**Check it worked:** type a key that differs between layouts (on `de`, the
`z` and `y` swap). `grep '^keymap' /etc/conf.d/keymaps` shows your layout.

> **If you see this:** the disk password prompt at start still uses the old
> layout. The startup image (which asks for the password) keeps its own
> copy of the layout, and only gets the new one when it's made again: at
> the next kernel update, or now with
> `sudo emerge --config sys-kernel/gentoo-kernel-bin` (or
> `sys-kernel/gentoo-kernel`, whichever `uname -r` and your host file say
> you have). Until then, type the password as on the old layout. A
> password made only of letters and digits that are in the same place on
> both layouts avoids the question.

### A different system logger

For example syslog-ng instead of sysklogd. On your Bunny system:

```sh
sudo nano /etc/bunny/bunny.toml
```

In `packages`, change `"app-admin/sysklogd"` to `"app-admin/syslog-ng"`;
in `services`, change `"sysklogd"` to `"syslog-ng"`. Save (Ctrl+O, Enter),
close (Ctrl+X), then:

```sh
sudo bunny switch
```

The plan shows syslog-ng added and sysklogd removed. For metalog, the names
are `app-admin/metalog` and `metalog`.

**Check it worked:**

```sh
rc-service syslog-ng status
```

says `status: started`.

### Cron: jobs at set times

Cron runs commands at set times (every night, every hour). Gentoo's
Handbook suggests cronie. Add two lines, then switch:

```sh
sudo nano /etc/bunny/bunny.toml
```

```toml
packages = [
    # …what's already there…
    "sys-process/cronie",
]
services = [
    # …what's already there…
    "cronie",
]
```

```sh
sudo bunny switch
```

The plan shows `sys-process/cronie` under "Packages to install", and
`cronie` under "Services to start at boot", marked "comes with
sys-process/cronie, installed in this switch": bunny installs the package
before it turns the service on, so one switch does both.

**Check it worked:**

```sh
rc-service cronie status
```

says `status: started`. Your own jobs then go in `crontab -e`, or as
scripts in `/etc/cron.daily/` and the like.

### Keep the clock right (time sync)

Computers' clocks drift. chrony sets yours from time servers on the
internet. The starter `bunny.toml` already has the two lines, commented
out:

```sh
sudo nano /etc/bunny/bunny.toml
```

Remove the `#` in front of `"net-misc/chrony",` (in `packages`) and of
`"chronyd",` (in `services`). No starter lines? Add those two yourself.
Then:

```sh
sudo bunny switch
```

**Check it worked:** a minute later,

```sh
chronyc tracking
```

shows `Leap status     : Normal`.

### Find files by name (file indexing)

`locate <name>` finds files instantly from an index of the disk. Add
`"sys-apps/plocate"` to `packages`, `sudo bunny switch`, then make the
index once:

```sh
sudo updatedb
```

The index is made again once a day by cron, so add [cron](#cron-jobs-at-set-times)
too, or it only changes when you run `sudo updatedb` yourself.

**Check it worked:**

```sh
locate bunny.toml
```

lists `/etc/bunny/bunny.toml`.

### Tab completion for commands

Pressing Tab after a command finishes its options and file names. Add
`"app-shells/bash-completion"` to `packages`, then `sudo bunny switch`.
Open a new terminal for it to apply.

**Check it worked:** type `rc-service ` (with the space) and press Tab
twice: it lists services, not files.

bunny's own commands need one more line, in your shell's start-up file:
see [Finish bunny's commands with Tab](tab-completion.md). That works with
or without this package.

### A fixed IP address

Usually the router hands out addresses and you don't need this. On the
network bunny installs (dhcpcd), put your values in place of the
placeholders: `<interface>` from `ip -br link` (like `enp3s0`); an
address, its `<prefix>` (`24` on most home networks, which means
255.255.255.0), the router's address and a DNS server from your own
network:

```sh
sudo tee -a /etc/dhcpcd.conf <<'EOF'
interface <interface>
static ip_address=<address>/<prefix>
static routers=<router address>
static domain_name_servers=<DNS server address>
EOF
sudo rc-service dhcpcd restart
```

With NetworkManager instead, `nmtui` (Edit a connection → IPv4
configuration → Manual) does the same in a menu.

**Check it worked:**

```sh
ip -br addr
```

shows your address on that interface.

## What this page can't do yet

- The choices marked "at install" need a new install to change. Your
  config comes with you (see [Set up the same system on another
  computer](another-computer.md)), so that's one command, but it erases
  the disk.
- The recipes are by hand until each one is a setting (planned: the
  locale, the logger, cron, time sync, a fixed address, file indexing).
- To see every choice an installed system has, all at once:
  `cat /etc/bunny/bunny.toml /etc/bunny/hosts/*.toml`.

*Last checked with bunny 0.2.0.*
