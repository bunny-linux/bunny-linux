# Helping test: send what confused you

*For anyone running Bunny Linux who'd like to help make it better. Before
this: [Install Bunny Linux](installing.md). After this: [What to do
first](after-installing.md). It's optional: skipping it changes nothing on
your computer, but the developers won't see where you got stuck.*

Bunny Linux is young, and the best way to make it better is to hear where
it's confusing. **Developer mode** records every bunny command exactly as you
saw it, and sends recordings with problems to the developers by itself, so
you don't have to copy and paste anything.

Set it up right after installing, before you start changing things: sign
in to GitHub first, so the first report can be sent.

## 1. Sign in to GitHub

Reports are sent as issues in a private repository, with your own GitHub
account. Install GitHub's command-line tool and sign in once:

```sh
bunny add dev-util/github-cli
gh auth login
```

Pick GitHub.com, HTTPS, and "Login with a web browser". Without a desktop,
it then says it can't copy the code or open a browser: that's expected.
Open `github.com/login/device` on another device (your phone works) and
type the code it shows.

## 2. Turn it on

```sh
sudo nano /etc/bunny/bunny.toml
```

Add at the end:

```toml
[dev]
report = "auto"     # record everything; send problems by themselves
name = "laptop"     # what to call this computer in reports
```

Save (Ctrl+O, Enter), close (Ctrl+X), and check:

```sh
bunny check
```

## 3. Use Bunny Linux

That's it. Every bunny command is recorded. One that fails, or has a line
starting with ⚠ or ✗, is sent by itself.

To send everything that's been recorded, including things that worked but
were confusing:

```sh
bunny report
```

It asks before sending, and `bunny report --dry-run` shows exactly what
would go. Your user name, host name, home folder and emails are replaced
with placeholders first. Every detail is in
[Developer mode, in detail](../reference/developer-mode.md).

## Also worth writing down

Recordings show what bunny printed, not what you expected. When something
surprised you, a line or two helps a lot: what you were trying to do, what
you expected, and which page of this Guide you were following. Add it as a
comment on the report's issue, open an issue on
[github.com/bunny-linux/bunny-linux](https://github.com/bunny-linux/bunny-linux/issues)
(the "Something was confusing" template asks the right questions), or say it
on the [Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo).

> **Found a security problem?** Something that lets someone get root, read
> what they shouldn't, or change your system without asking: please don't
> post it in an issue or on Fluxer. Report it privately with the
> **Report a vulnerability** button on the repository's
> [Security tab](https://github.com/bunny-linux/bunny-linux/security).
> [SECURITY.md](https://github.com/bunny-linux/bunny-linux/blob/main/SECURITY.md)
> explains what counts and what happens next.

Trying it on a computer that isn't on the [Tested on](../reference/tested-hardware.md)
page yet? Say what it is too, so it can be added.

## Turning it off

Remove the `[dev]` section, or set `report = false`. Nothing is recorded or
sent after that.
