# Turn on the firewall

*For anyone who wants to stop other computers connecting to theirs. Before
this: [Start a program at boot](services.md). After this: [Check that
everything is in order](status.md).*

A **firewall** decides which connections from other computers are let in.
With it on, programs on your computer can still reach the internet as
usual, but nobody on your network can connect *to* your computer unless
you've opened that door on purpose.

A fresh Bunny Linux install doesn't run one. On a laptop that joins café
and school Wi-Fi, it's a good idea. Bunny Linux uses **ufw**
("uncomplicated firewall"), which is exactly what it sounds like.

## Turn it on

Add the program and its service. Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Add `"net-firewall/ufw"` to `packages` and `"ufw"` to `services`:

```toml
packages = [
    # …what you already have…
    "net-firewall/ufw",
]
services = ["ufw"]
```

(Keep whatever else was in those lists.) Save, close, then:

```sh
sudo bunny switch
```

The plan shows the package, the service, and, if you use SSH or KDE
Connect, a section like this:

```text
Firewall (ufw), before it's turned on:
  + allow SSH (ufw allow ssh): sshd starts at boot here
```

That's bunny opening the doors your config already needs **before** the
firewall goes up. Without it, turning the firewall on while you're
connected over SSH would cut you off mid-sentence.

Press Enter. Then turn it on:

```sh
sudo ufw enable
```

You should see `Firewall is active and enabled on system startup`.

## See what's allowed

```sh
sudo ufw status
```

```text
Status: active

To                         Action      From
--                         ------      ----
22/tcp                     ALLOW       Anywhere
```

Everything not in that list is blocked from outside.

## Open a door yourself

Running something others should reach, like a game server on port 25565?

```sh
sudo ufw allow 25565/tcp
```

And to close it again:

```sh
sudo ufw delete allow 25565/tcp
```

bunny only ever *adds* the few rules your config needs. It never removes a
rule, and it leaves the ones you add yourself alone.

## If you see this

> **`ERROR: problem running` when bunny adds a rule**
>
> ufw says this when its service hasn't started yet, even though it saved
> the rule. bunny checks ufw's own file afterwards, so you'll only hear
> about it if the rule really wasn't saved.

Every detail: [`services`, the ufw part](../reference/config.md#services).
