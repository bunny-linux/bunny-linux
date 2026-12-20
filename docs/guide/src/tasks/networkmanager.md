# Move the network to NetworkManager

*For anyone whose Bunny Linux system is installed and starts, and who wants
the network run by NetworkManager (a desktop's Wi-Fi menu, `nmcli`). Before
this: [What to do first](../start/after-installing.md). After this: your
desktop's network menu works.*

**What you'll have at the end:** NetworkManager starting at boot and
handling wired and Wi-Fi together, your Wi-Fi network remembered, and
dhcpcd and iwd (the install's own network programs) gone.

A fresh install connects with **dhcpcd** (wired: it asks the router for an
address) and **iwd** (Wi-Fi). That's small and works on its own, but
desktops talk to **NetworkManager** instead. Only one of them should run
the network: two programs managing the same network card fight over it,
and the connection comes and goes.

## 1. Change your config

On your Bunny system, open your config:

```sh
doas nano /etc/bunny/bunny.toml
```

- add `"net-misc/networkmanager"` to `packages`, and `"NetworkManager"` to
  `services`;
- take out `"net-misc/dhcpcd"` and `"net-wireless/iwd"` from `packages`, and
  `"dhcpcd"` from `services`.

`"iwd"` is in your computer's own file, `/etc/bunny/hosts/<name>.toml`, under
`services`. Take it out there too:

```sh
doas nano /etc/bunny/hosts/$(hostname).toml
```

## 2. Look at the plan

```sh
bunny plan
```

Near the services you'll see:

```
Network: NetworkManager takes over from dhcpcd, iwd.
  It starts at the next restart, not during this switch, so the
  connection you're using now (SSH, Wi-Fi) keeps working until then.
  It doesn't know your Wi-Fi network yet: after restarting, connect once with
      bunny wifi
Stops starting at boot (NetworkManager handles the network):
  - dhcpcd
  - iwd
```

Why it waits: starting NetworkManager now would take the network away from
iwd at once and cut the connection you're using, which matters if you're
connected over SSH. So NetworkManager is only set to start at boot, and
dhcpcd and iwd are only set *not* to: all three keep doing what they do now
until you restart.

Further up, under "Packages not in your config (would be removed)", the
plan lists `net-misc/dhcpcd` and `net-wireless/iwd`.

## 3. Switch, then restart

```sh
doas bunny switch
```

Answer `y` when it asks. Near the end you should see:

```
  ✓ dhcpcd no longer starts at boot (NetworkManager takes over at the next restart).
  ✓ iwd no longer starts at boot (NetworkManager takes over at the next restart).
```

(If their packages were removed first, you'll see "no longer starts at
boot (net-misc/dhcpcd was removed)" instead; it's the same result.)

```sh
doas reboot
```

## 4. Join your Wi-Fi once

NetworkManager doesn't know the networks iwd knew. On the computer itself
(or plugged in with a cable), join yours:

```sh
doas bunny wifi
```

Pick your network by its number and type the password. NetworkManager
remembers it from then on. (`nmcli device wifi connect "your network" --ask`
does the same.) Wired connections work without this step.

## Check it worked

On your Bunny system:

```sh
bunny status
```

It shows no "Also starting at boot, not in your config: dhcpcd" line, and
no "not applied yet" changes.

<!-- OpenRC only: another init system replaces this block. -->
> **OpenRC:** to see the boot list itself, run `rc-update show default`.
> `NetworkManager` is listed; `dhcpcd` and `iwd` aren't. `rc-status` shows
> which are running right now.

> **If you see this:** `Also starting at boot, but not in your config (left
> alone): dhcpcd` in the plan, after moving to NetworkManager.
> bunny 0.2.0 and older only took a network service out of the boot list when
> its package was removed, and dhcpcd's package can stay installed (another
> package still needs it, or you said no to the cleanup). Update bunny, and
> the next `doas bunny switch` takes it out. With an older bunny, by hand:
> `doas rc-update del dhcpcd default`.

## What this can't do

- **Your Wi-Fi passwords don't move over** from iwd to NetworkManager. You
  join each network once (step 4).
- **A package can stay installed** if something else still needs it: the
  switch then keeps `net-misc/dhcpcd` but still stops it starting at boot.
  `bunny plan` lists what will really be removed.
- **Keeping iwd as NetworkManager's Wi-Fi backend** (NetworkManager's
  `wifi.backend=iwd`) needs iwd running: leave `"iwd"` in `services` and
  bunny leaves it at boot. Setting the backend itself isn't something bunny
  does yet: it's a `[files]` file, like the one below.
- **NetworkManager missing:** if `net-misc/networkmanager` isn't installed
  (a typo, or the install failed), bunny keeps dhcpcd and iwd at boot and
  says so, so the computer doesn't come back with no network at all.

## Optional: if the computer stops answering over Wi-Fi

Skipping this costs nothing unless you see the problem: on some laptops
(Intel Wi-Fi especially), NetworkManager's Wi-Fi power saving makes the
computer stop answering over the network after it's been idle for a while:
SSH and ping time out, although its own internet still works. Turning
power saving off is a small file, kept with your config so every computer
gets it. On your Bunny system:

```sh
doas mkdir -p /etc/bunny/files
printf '[connection]\nwifi.powersave = 2\n' | doas tee /etc/bunny/files/wifi-powersave.conf
```

Then in `/etc/bunny/bunny.toml`:

```toml
[files]
"/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
```

`doas bunny switch` copies it in. It counts from the next time
NetworkManager starts:

```sh
doas rc-service NetworkManager restart
```

`2` means off; `3` turns it back on. See [`[files]`](../reference/config.md#files).

## Optional: a DNS cache

Skipping it costs a little speed: every name lookup goes out to your router
or DNS server again. Once you're on NetworkManager, one line keeps repeat
lookups on the computer (faster, and kinder to a Pi-hole):

```toml
[network]
dns_cache = true
```

See [`[network]`](../reference/config.md#network).

Next: [Services](services.md) for what else starts at boot, or
[Install a program](install.md).
