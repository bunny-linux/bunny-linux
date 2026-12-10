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
