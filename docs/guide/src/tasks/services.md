# Start a program at boot (services)

*For anyone who wants a background program (an SSH server, a firewall,
printing) started at boot. Before this: [Install a program](install.md).
After this: [Turn on the firewall](firewall.md).*

Some programs run quietly in the background the whole time the computer is
on: the SSH server, the firewall, NetworkManager, a print service. Linux
calls these **services**. On Bunny Linux, **OpenRC** starts them (it's the
first program that runs at boot, the "init system").

You don't have to learn OpenRC's commands to use them. You list the
services you want in `bunny.toml`, and bunny makes sure they start.

## Start one at boot

Say you want to log in to this computer from another one with SSH. The
service is called `sshd`. Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Find the `services` line near the top (above the first `[section]`) and add
`"sshd"` to it. If there's no such line yet, add one:

```toml
services = ["sshd"]
```

Save (Ctrl+O, Enter) and close (Ctrl+X). Then:

```sh
sudo bunny switch
```

You should see it in the plan:

```text
Services to start at boot (OpenRC):
  + sshd
```

Press Enter. bunny turns it on for every boot **and** starts it right now,
so you don't need to restart.

> **Where do the names come from?** They're the file names in
> `/etc/init.d/`. Run `ls /etc/init.d/` to see every service your system
> has. A service only shows up there once the program that brings it is
> installed, so add the package first (`bunny add …`), then the service.

## Stop one starting at boot

Take its name out of `services` and switch.

One thing to know: **bunny doesn't turn off services you didn't list.**
Some are started by Gentoo itself, early in boot, and turning them off could
stop the computer from starting. Instead, `bunny plan` shows them under
"Also starting at boot, but not in your config", so you can see them, with
the lines that would add them to `bunny.toml`:

```
Also starting at boot, but not in your config (left alone):
  · tlp
  To have it in your config too, add this line to /etc/bunny/bunny.toml, right
  after the `[` of `services`:

    "tlp",
```

Add them if you turned the service on yourself and want it on your next
computer too: open the file (`doas nano /etc/bunny/bunny.toml`), find the line
that starts with `services = [`, and paste right after its `[`. If your config
has no `services` list yet, bunny shows a whole one to paste at the top of the
file. To check it worked, run `bunny plan` again: the service isn't listed
there any more.

If you're sure you want one gone, turn it off the usual OpenRC way:

```sh
sudo rc-update del <name> default
```

## Check what's running

```sh
rc-status
```

This lists every service and whether it's `started`, `stopped` or
`crashed`. Nothing changes; it's only a look.

To restart one (after changing its settings, for example):

```sh
sudo rc-service sshd restart
```

That's OpenRC's own command, and bunny is fine with it.

## A few that come with extra care

- **NetworkManager.** If another network service is already running (iwd,
  dhcpcd), starting NetworkManager straight away would cut your connection,
  maybe the very SSH session you're typing in. So bunny only turns it on for
  the next boot and asks you to restart. The old network services you took
  out of `services` stop starting at boot at the same time. See
  [Move the network to NetworkManager](networkmanager.md).
- **ufw (the firewall).** Before turning it on, bunny opens the doors the
  rest of your config needs (SSH, KDE Connect), so you don't lock yourself
  out. See [Turn on the firewall](firewall.md).
- **elogind.** A desktop needs it. bunny starts it a little earlier in boot
  than other services, as Gentoo recommends. You normally get it from
  `[desktop] wayland = true` rather than by listing it.

Every detail: [`services`](../reference/config.md#services).

*Last checked with bunny 0.3.0.*
