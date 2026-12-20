# Keep your own system files in the config

*For anyone who needs a small file in `/etc` (a NetworkManager setting, a
login screen's config) and wants it kept with the config. Before this: [What
to do first](../start/after-installing.md). After this: [Check that
everything is in order](status.md).*

Sometimes the right fix is a small file in `/etc`: a NetworkManager
setting, a login screen's config, a rule for a program. On plain Gentoo
you'd write it by hand on each computer and forget it exists. On Bunny
Linux you can keep it **next to your config**, and bunny puts it in place
on every computer that uses that config.

## Add one

Say you want Wi-Fi power saving off, because your laptop's Wi-Fi keeps
dropping. NetworkManager reads that from a small file. First, make the
file in your config folder:

```sh
sudo mkdir -p /etc/bunny/files
sudo nano /etc/bunny/files/wifi-powersave.conf
```

Write what the file should contain:

```ini
[connection]
wifi.powersave = 2
```

Save and close. Then tell bunny where it goes. In `bunny.toml`, at the end:

```toml
[files]
"/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
```

On the left, where the file should end up. On the right, where you keep it,
relative to `/etc/bunny`. Then:

```sh
sudo bunny switch
```

The plan shows it with a `+` (a new file) or a `~` (it'll change). Press
Enter, and it's copied into place. If a file was there before, it's saved
first, and undo puts it back.

## Change it later

Edit your copy in `/etc/bunny/files/`, then switch. Don't edit the one in
`/etc/NetworkManager/…` directly: the next switch would put your copy back.

## Only root should read it?

For a file with a password or a key in it:

```toml
[files]
"/etc/some-program/secret.conf" = { source = "files/secret.conf", mode = "0600" }
```

`0600` means only root can read it. (If you put your config on GitHub with
`bunny publish`, remember the file goes with it: keep real secrets out, or
keep that repository private.)

## What it can't do (yet)

- Files only go under `/etc` and `/usr/local`, not in your home folder.
  Your own dotfiles (Hyprland's config, your shell) keep their own place
  for now; keeping those in the config is on the plan.
- Whole folders and templates aren't supported, just plain files.
- Taking a line out of `[files]` leaves the file where it is. bunny never
  deletes it, since something may still use it.

Every detail: [`[files]`](../reference/config.md#files).
