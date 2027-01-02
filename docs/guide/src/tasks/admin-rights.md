# Admin rights: sudo or doas

*For anyone who'd rather type `doas` than `sudo`, or wants to know the
difference. Before this: [What to do first](../start/after-installing.md).
After this: nothing you need; the next page under System and security is
[Secure Boot](secure-boot.md).*

Changing the system (installing programs, `bunny switch`) needs admin
rights. You get them for one command at a time by putting `sudo` (or
`doas`) in front of it. Both do the same job; the difference is taste:

- **sudo** is what almost every distro and guide uses. It's the default.
- **doas** is much smaller and simpler, with a config file you can read in
  ten seconds. Many Gentoo users like it for that.

Pick whichever you're used to. You can change your mind later.

## Choose one

Add a `[security]` section at the end of `bunny.toml`
(`sudo nano /etc/bunny/bunny.toml`):

```toml
[security]
privilege = "doas"   # or "sudo"
persist = true       # don't ask for your password again for a few minutes
admins = ["you"]     # your user name
```

Use your own user name in `admins` (`whoami` prints it). Save, close, and
switch, using the tool you have **today**:

```sh
sudo bunny switch
```

The plan shows the new tool being installed and your name joining the
`wheel` group (on Linux, "wheel" is the traditional name for "people who
may become admin"). Press Enter.

From then on, type `doas` where guides say `sudo`:

```sh
doas bunny switch
```

The old tool stays installed until you take it out of `packages`
yourself, so there's never a moment where you can't become admin.

> **Why `persist` takes a minute with doas:** Gentoo's prebuilt doas
> doesn't include the "remember my password" feature, so bunny compiles it
> with it. It's small; it takes under a minute.

## Give someone else admin rights

Add their user name to `admins` and switch. They need to log out and back
in once before it works.

## The safety checks

Getting this wrong could lock everyone out of admin, so bunny is careful:

- It **checks the new settings with the tool's own checker** before putting
  them in place. If the checker says no, nothing is changed.
- It **never removes anyone** from `wheel`.
- If nobody would be left with admin rights, or a name in `admins` isn't a
  real user, it stops before changing anything and tells you why. When nobody
  would be left, `bunny plan` also shows the line that adds you, and where it
  goes. Put your own user name where it says `<your user name>`.

If you have your own doas rules (say, `nopass` for one command), they're
kept: bunny writes its one rule first and leaves yours after it.

Every detail: [`[security]`](../reference/config.md#security).
