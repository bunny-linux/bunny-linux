# Security

bunny runs as root. It installs systems, erases disks when you ask it to,
writes to `/etc` and `/boot`, and changes what your computer starts. So a
mistake in bunny isn't just a bug: it can matter to everyone who uses it.
If you've found one, thank you for taking the time. Here's how to tell us.

## How to report a problem privately

Please **don't open a public issue** for a security problem. Use GitHub's
private reporting instead:

1. Go to the [Security tab](https://github.com/bunny-linux/bunny-linux/security)
   of this repository.
2. Click **Report a vulnerability**.
3. Tell us what you found, how to make it happen, and what someone could do
   with it. Rough notes are fine; you don't need a polished write-up or a
   working exploit.

Only you and the maintainers can see the report. We'll talk it through
with you there, fix it, and credit you when the fix is out (unless you'd
rather we didn't).

## What has been checked, and what hasn't

So you know where things stand:

- **Checked on every change:** known security problems in the libraries bunny
  uses, and extra rules for the parts that could erase a disk or stop a
  computer from starting
  ([docs/ROOT-PATHS.md](docs/ROOT-PATHS.md#review-gates-the-hotspots)).
  Every night, bunny's tests run in virtual machines.
- **Not checked yet:** nobody from outside the project has gone through bunny
  for security. Most of the code was written with AI, and one person decides
  what goes in. We're doing a first review of our own in January 2027, but
  that's not the same as somebody else's eyes.

If you know this kind of work, a look at one part is already a real help. You
don't have to read all of it, and "this worries me, I'm not sure why" is worth
sending.

## What counts

- **bunny itself**: the `bunny` command and everything it does as root
  (`install`, `switch`, `rollback`, `clean`, the boot menu entries, the
  files it writes).
- **The installers**: `bunny install`, the graphical installer, and the
  install scripts in `tools/`.
- **The USB image build**: `tools/build-iso.sh` and what ends up on the
  live USB.
- **Release files**: the binaries, USB images and checksums on the
  [Releases page](https://github.com/bunny-linux/bunny-linux/releases), and
  the GitHub Actions workflows that build them.

Looking for where to start? [docs/ROOT-PATHS.md](docs/ROOT-PATHS.md) maps
every part of bunny that changes a system as root, with its safety net and
what to look at first.

## What doesn't

- **Problems in Gentoo's packages** (the kernel, OpenSSH, a desktop, any
  program bunny installs for you) belong to Gentoo and the program's own
  developers. Please report them on
  [Gentoo's Bugzilla](https://bugs.gentoo.org/) (choose the "Gentoo Security"
  product). Gentoo's security team publishes fixes as GLSAs, and
  `bunny status` tells you when one affects your system.
- If you're not sure which side a problem is on, report it here anyway.
  We'll help work out where it goes.

## Which versions get fixes

Only the **latest release**. Bunny Linux is young and moves quickly, so older
versions don't get fixes of their own. If you're on one, updating is the fix.
A security problem in bunny doesn't wait for the next planned release: it gets
a small release of its own, with only that fix.

## What to expect

Bunny Linux is a small project run by volunteers, so we can't promise
response times. But every report is read, and a real security problem comes
before anything else we're working on.
