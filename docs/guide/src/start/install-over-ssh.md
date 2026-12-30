# Install from another computer (SSH)

*For anyone installing Bunny Linux who'd rather type and paste on the
computer they already use. Before this: [Get online](installing.md#3-get-online)
on the live USB. After this: back to
[Install](installing.md#5-install), or [write your config
first](config-first.md).*

At the end of this page you have a terminal on your other computer that's
connected to the live USB, where copy and paste work: commands from this
Guide, or a config you keep on that computer. The install itself still runs
on the new computer's own keyboard (why is below).

**What skipping it costs:** nothing. Everything can be typed on the new
computer itself; this page only saves typing, mostly for a long config.

**On the live USB** (the new computer), in short:

```sh
passwd
```

```sh
echo 'PermitRootLogin yes' >> /etc/ssh/sshd_config
```

```sh
rc-service sshd start
```

```sh
ip -br addr
```

**On the other computer**, with the address from `ip -br addr` in place of
`<its address>`:

```sh
ssh root@<its address>
```

Each step, what it does and what you should see, is below.

## 1. Let the live USB accept SSH

**SSH** is a remote terminal: you type on one computer, the commands run on
another. The live USB has an SSH server, but it's off, and its `root`
account has no password, which SSH won't accept. **On the live USB:**

Give `root` a password (it asks for it twice; nothing shows as you type):

```sh
passwd
```

You should see `passwd: password updated successfully`. Let `root` log in
over SSH with that password:

```sh
echo 'PermitRootLogin yes' >> /etc/ssh/sshd_config
```

It prints nothing. Start the SSH server:

```sh
rc-service sshd start
```

You should see `* Starting sshd ... [ ok ]`.

> **Warning:** anyone on the same network who knows that password can now
> log in as root on the live USB. Pick one that isn't easy to guess, and
> don't do this on a network you don't trust (a café's Wi-Fi). Nothing is
> kept: the password and the setting are gone when the USB restarts.

## 2. Find its address

```sh
ip -br addr
```

You see one line per network connection:

```text
lo       UNKNOWN  127.0.0.1/8 ::1/128
wlan0    UP       192.168.1.42/24 fe80::…/64
```

The address is on the line that says `UP` (`wlan0` for Wi-Fi, often `eth0`
or `enp…` for a cable): the number before the `/`. In this example it's
`192.168.1.42`; yours is different.

## 3. Connect from the other computer

**On the other computer**, with the address you found in place of
`<its address>`:

```sh
ssh root@<its address>
```

The first time, it asks whether you trust the computer's fingerprint
(`Are you sure you want to continue connecting (yes/no/[fingerprint])?`):
type `yes`. Then type the password from step 1. You get the live USB's
`bunny-live #` prompt, and copy and paste work like in any terminal.

> **If you see this:** `WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!`
> Your computer remembers a different system at that address (often the one
> this computer had before, or an earlier start of the USB, which makes a
> new key each time). You just started SSH yourself, so the new key is
> right. **On the other computer**, forget the old one, then connect again:
>
> ```sh
> ssh-keygen -R <its address>
> ```
>
> You'll see it once more after installing, since the installed system has
> its own key; run the same line then.

> **If you see this:** `'xterm-foot': unknown terminal type` (or `clear`,
> nano or `bunny` acting strangely). Your terminal told the USB its name,
> and the USB doesn't know it. It knows kitty's; for any other (foot,
> Alacritty, WezTerm, Ghostty…), use a name every system knows, for this
> session. **In the SSH session:**
>
> ```sh
> export TERM=xterm-256color
> ```

> **If you see this:** `Permission denied, please try again.` The password
> was mistyped, or step 1's `PermitRootLogin` line is missing (it has to be
> added before `rc-service sshd start`; if you started it first, run
> `rc-service sshd restart` on the live USB).

> **If you see this:** `Connection refused` when you connect again after an
> install (bunny 0.3.0 and older). The install stopped the USB's SSH server.
> Start it again **on the new computer**, on the live USB:
>
> ```sh
> rc-service sshd restart
> ```

## 4. What to do over SSH, and what not

Over SSH, do the parts that are mostly typing:

- [See what will happen](installing.md#4-see-what-will-happen-optional):
  `bunny install --dry-run`.
- [Write your config first](config-first.md), and check it.

> **Warning:** **run the `bunny install` that really installs on the new
> computer's own keyboard, not over SSH.** It runs for a long time (all
> night if it compiles everything), and if the SSH connection drops (the
> other computer sleeps, the Wi-Fi blinks), the install stops halfway and
> starts over from the beginning next time. The files you made over SSH are
> on the new computer already, so nothing needs copying.

## 5. Keep a copy of your config

The live USB forgets everything when it restarts. To keep the config you
wrote, **on the other computer, in a second terminal** (not the SSH
session):

```sh
scp root@<its address>:bunny.toml ~/
```

It shows `bunny.toml  100%` and the size. The file is now in your home
folder on the other computer.

## Check that it worked

**In the SSH session:**

```sh
hostname
```

It says the live USB's name (`bunny-live`), not your other computer's: the
commands you type there run on the new computer.

## What it can't do

- The install over SSH isn't safe from a dropped connection (step 4). A
  `tmux` or `screen` session would keep it running, but the live USB
  doesn't have either yet.
- Logging in with a key instead of a password isn't set up on the live USB;
  copying a key in with `ssh-copy-id root@<its address>` works after step 1,
  but it's gone again at the next restart.

Next: [Install](installing.md#5-install), on the new computer's own
keyboard.

*Last checked with bunny 0.2.0.*
