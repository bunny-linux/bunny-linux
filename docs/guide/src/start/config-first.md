# Write your config before installing

*For anyone installing Bunny Linux who wants to see and change the whole
system description before anything is installed. Before this: [Get
online](installing.md#3-get-online) on the live USB (and, if you like,
[connect from another computer](install-over-ssh.md) to type more easily).
After this: [Restart](installing.md#6-restart).*

At the end of this page Bunny Linux is installed from a config you wrote
and checked first, like NixOS's `configuration.nix`: the install follows
the file from the very first package.

**What skipping it costs:** nothing you can't change later. The plain
[`bunny install`](installing.md#5-install) asks the same questions and
writes the same kind of config, which you can edit and apply afterwards.
Writing it first only saves a second round of building when you already
know you want, say, everything compiled with your own compiler options or a
different kernel.

**On the live USB**, in short:

```sh
bunny install --new-config bunny.toml
```

```sh
bunny install --dry-run --config bunny.toml
```

```sh
bunny install --config bunny.toml
```

Each step, what it does and what you should see, is below.

## 1. Write the config

Nothing is erased in this step:

```sh
bunny install --new-config bunny.toml
```

It asks your user name, the computer's name, which software may be
installed and how programs are installed (the same questions as
[Install](installing.md#5-install), and the same answers), writes
`bunny.toml` in the current folder (`✓ Wrote bunny.toml.`), and opens it in
nano. If a `bunny.toml` is already there, it stops instead and says so: it
never writes over a file. To use vim
instead, add `--editor vim`.

Change what you like, save (Ctrl+O, Enter in nano) and close (Ctrl+X).
bunny checks the file as soon as you close it, and says
`✓ The config looks good.` Every setting is explained in
[bunny.toml, every setting](../reference/config.md).

> **If you see this:** a `•` line naming `bunny.toml`, a line number and
> what's wrong there (a typo in a setting's name, a missing quote), then
> `Edit it again? (no stops here; the file keeps your edits and the mistake) [Y/n]`.
> Press Enter to open the file again and fix that line. Nothing was
> installed.
>
> Answering `n` stops there and leaves `bunny.toml` exactly as you saved
> it, mistake included, so none of your changes are lost. bunny says so,
> and what to do next:
>
> ```text
> ✗ Stopped. Nothing was installed or erased.
>   bunny.toml keeps your changes, with the mistake above.
>   Fix that line (nano bunny.toml), then check the file with:
>     bunny install --dry-run --config bunny.toml
> ```
>
> Open it again with `nano bunny.toml`, fix the line the message named, and
> check it with step 2. (bunny 0.2.0 asked `(no keeps the starter settings
> that work)` here instead, which wasn't true: it also left the mistake in
> the file.)

## 2. See what the install will do

```sh
bunny install --dry-run --config bunny.toml
```

It asks the questions that are about this computer rather than the system
(which disk, the recommended setup, your user name and the computer's name
again, the time zone and the keyboard), then lists each step of the install
and what it does, without changing anything. It doesn't ask for a password:
nothing is encrypted and no account is made. The list should end with
`Dry run finished. Nothing was changed.`

## 3. Install from it

```sh
bunny install --config bunny.toml
```

The same questions as [Install](installing.md#5-install), except the two
about software, which the file answers: the disk, the recommended setup,
the confirmation (typing the disk's name), your user name and the
computer's name (type the same ones as in the file), the time zone, the
keyboard and your password. Then the install. The install follows the file from the
very first package: which licences, compiling everything (and with which
compiler options), and the kernel. It ends with:

```text
✓ Bunny Linux is installed on /dev/<your disk>.
Your config is in /etc/bunny/bunny.toml (and this computer's settings in
/etc/bunny/hosts/<computer name>.toml). It's already applied: bunny status shows ✓.
```

### The same in one go: `--edit`

```sh
bunny install --edit
```

asks the usual questions, then opens the config before anything is
installed. Save and close, and the install carries on from it. It's quicker
when you only want to change a line or two; the three steps above are
better when you want to keep the file or write it over SSH.

> **If you see this:** `Edit it again? (no stops here; the file keeps your
> edits and the mistake) [Y/n]` after closing the editor. The file still
> has a mistake (the `•` line above the question names the line). Press
> Enter to fix it. Answering `n` stops the install there, before anything
> is erased, and the message names the file your edits are in (a temporary
> one, `/tmp/bunny-install-config/bunny.toml`, which the live USB keeps
> until it restarts). To carry on from it, fix that line, then, **on the
> live USB**:
>
> ```sh
> bunny install --config /tmp/bunny-install-config/bunny.toml
> ```
>
> or start again with `bunny install --edit`.

With your own config (`bunny install --config bunny.toml --edit`), the file
opens later, inside the new system, after the base system is installed and
before your config is applied. There, answering `n` to `Edit it again? (no
puts back the config from before, and goes on) [Y/n]` puts your config back
as it was before you edited it (it was checked before the install started),
keeps your edits next to it as `/etc/bunny/bunny.toml.edited`, and the
install finishes with your config as it was. bunny prints the two commands
that apply your edits, with the admin command your config chose under
`[security]`: `sudo` (the default), or `doas` if it says
`privilege = "doas"`. The commands below use `sudo`; with doas, type `doas`
in its place. **On your new system**, after restarting, fix the line it
named in `/etc/bunny/bunny.toml.edited` (`sudo nano
/etc/bunny/bunny.toml.edited`), then put it in place and apply it:

```sh
sudo cp /etc/bunny/bunny.toml.edited /etc/bunny/bunny.toml
```

```sh
sudo bunny switch
```

To check it worked:

```sh
bunny status
```

The `Config` line should read `✓ Config        the system matches your config`.

## Options that answer questions ahead of time

Options answer the install's questions before it asks them, so they aren't
asked. Add them to step 2 and step 3 alike (every one is in
[bunny install, in detail](../reference/install.md)):

| Option | What it does |
|---|---|
| `--swap 8G` | A swap file on disk too (8 GB here). |
| `--no-zram` | No compressed swap in memory. |
| `--hibernate` | Set up hibernation (a swap file as big as your memory). |
| `--no-encrypt` | Don't encrypt the disk. Anyone with the computer can then read it. |
| `--licenses free` | Free software only (`firmware`, the default, adds firmware; `all` accepts everything). |
| `--compile-all` | Compile everything on this computer instead of downloading ready-made programs. |
| `--home-disk <second disk>` | Keep `/home` on a second disk, like `sda` (erased too, unlocked with the same password). |
| `--edit` | Change the config before anything is installed. |
| `--new-config bunny.toml` | Write the config first and stop (step 1). |
| `--config github:<your GitHub name>/<repository>` | Install from your own config, kept in a GitHub repository. |

## Keep the file

The live USB forgets everything when it restarts. Before restarting, the
file is safe inside the new system (`/etc/bunny/bunny.toml`). To keep a
copy on another computer too, see
[Keep a copy of your config](install-over-ssh.md#5-keep-a-copy-of-your-config);
once the system is installed, [keep it in git](after-installing.md#keep-your-config-in-git).

## Check that it worked

After [restarting](installing.md#6-restart) into the new system, as your
user:

```sh
bunny status
```

The first line should be `✓ Config        the system matches your config`.
Then check it's your file, with the changes you made:

```sh
less /etc/bunny/bunny.toml
```

(`q` closes it.)

## What it can't do

- The questions about the disk, encryption and your password can't go in
  the file: they're about this computer, not the system, and a password
  never belongs in a file. Options (above) answer the disk and encryption
  ones.
- The user name and the computer's name are asked again at the install,
  even though the file has them. Type the same ones as in the file.

*Last checked with bunny 0.2.0.*
