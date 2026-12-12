# Move the network to NetworkManager

A fresh Bunny Linux install connects with **dhcpcd** (wired) and **iwd**
(Wi-Fi). That's small and works on its own. Desktops usually want
**NetworkManager** instead: it's what the desktop's Wi-Fi menu and `nmcli`
talk to, and it handles wired and Wi-Fi together.

## 1. Change your config

In `/etc/bunny/bunny.toml`:

- add `"net-misc/networkmanager"` to `packages`, and `"NetworkManager"` to
  `services`;
- take out `"net-misc/dhcpcd"` and `"net-wireless/iwd"` from `packages`, and
  `"dhcpcd"` from `services`.

`"iwd"` is in your computer's own file, `/etc/bunny/hosts/<name>.toml`, under
`services`. Take it out there too.

When the switch removes dhcpcd and iwd, it also stops them starting at boot.

## 2. Look at the plan

```sh
bunny plan
```

Near the services you'll see:

```
Network: NetworkManager takes over from dhcpcd, iwd.
  It starts at the next restart, not during this switch, so the
  connection you're using now (SSH, Wi-Fi) keeps working until then.
```

bunny doesn't start NetworkManager during the switch: it would take the
network away from iwd at once, and cut the connection you're using, which
matters if you're connected over SSH.

## 3. Switch, then restart

```sh
sudo bunny switch
```

```sh
sudo reboot
```

## 4. Join your Wi-Fi once

NetworkManager doesn't know the networks iwd knew. On the computer itself
(or wired), join yours:

```sh
sudo bunny wifi
```

Pick your network by its number and type the password. NetworkManager
remembers it from then on. (`nmcli device wifi connect "your network" --ask`
does the same.) Wired
connections work without this step.

## If the computer stops answering after a while

On some laptops (Intel Wi-Fi especially), NetworkManager's Wi-Fi power
saving makes the computer stop answering over the network after it's been
idle for a while: SSH and ping time out, although its own internet still
works. bunny doesn't manage this setting yet. To turn power saving off,
create `/etc/NetworkManager/conf.d/wifi-powersave.conf` with:

```
[connection]
wifi.powersave = 2
```

Then restart NetworkManager:

```sh
sudo rc-service NetworkManager restart
```

## If the computer stops answering over Wi-Fi

With Intel Wi-Fi, NetworkManager's power saving can make a laptop stop
answering (SSH, pings) after it's been idle for a while. Turning it off is a
small file, kept with your config so every computer gets it:

```sh
doas mkdir -p /etc/bunny/files
printf '[connection]\nwifi.powersave = 2\n' | doas tee /etc/bunny/files/wifi-powersave.conf
```

Then in `/etc/bunny/bunny.toml`:

```toml
[files]
"/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
```

`bunny switch` copies it in. It counts from the next time NetworkManager
starts (`doas rc-service NetworkManager restart`, or restart the computer).
`2` means off; `3` turns it back on. See [`[files]`](../reference/config.md#files).
## A DNS cache

Once you're on NetworkManager, one line keeps repeat name lookups on the
computer (faster, and kinder to a Pi-hole):

```toml
[network]
dns_cache = true
```

See [`[network]`](../reference/config.md#network).
