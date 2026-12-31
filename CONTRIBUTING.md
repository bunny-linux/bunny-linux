# Helping with Bunny Linux

Hi, and thanks for stopping by. Bunny Linux is Gentoo, described in one
file the way NixOS does it: you write down what your computer should have,
and bunny makes it so, with an undo button and errors in plain English.
It's young (alpha), and it gets better every time someone tries it and
says what went wrong.

**You don't need to code to help.** Most of what makes a distro good isn't
code.

## Ways to help

- **Try it and tell us what confused you.** This is the most useful thing
  right now. Install it in a VM or on a spare computer, follow
  [the Guide](https://bunnylinux.org/guide/), and every time
  you had to guess, search elsewhere, or got surprised, tell us. "I didn't
  know what to type here" is a great bug report.
- **Make the Guide better.** It should never assume you know Gentoo or
  NixOS. If a page skipped a step, fix it or tell us which step. The Guide
  is plain Markdown in `docs/guide/src/`.
- **Write a recipe** for something you set up: a desktop, an app, a
  piece of hardware. Copy-paste steps, what each does, what you should see.
- **Make art.** Bunny's art is made by people, never generated. Wallpapers,
  icons, a login screen: talk to us first so it fits together.
- **Write code.** Pick something from the [roadmap](docs/ROADMAP.md), or
  ask on Fluxer for a good first task. The map of the code, the tests and
  the rules are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Review.** Read a pull request, run its "How to test in the VM" steps,
  and say what you saw. [docs/ROOT-PATHS.md](docs/ROOT-PATHS.md) is the map
  for reviewers: every part of bunny that changes a system as root, and
  what to look at first.

## Where we need you most

Some things one person can't do well alone:

- **Do you use a screen reader, a magnifier or only a keyboard?** Try the
  installer and tell us where you got stuck. We haven't tested this
  properly, and you'll know things we don't.
- **Do you speak another language?** Bunny only speaks English today, and
  its messages can't be translated yet. Tell us which language you'd help
  with, so we know where to start.
- **Do you know Linux security?** Read the parts of bunny that run as root
  ([docs/ROOT-PATHS.md](docs/ROOT-PATHS.md)) and tell us what worries you.
  Nobody from outside has done that yet, and [SECURITY.md](SECURITY.md) says
  what has been checked and what hasn't.
  In time, we'd like a second person who can publish a security fix when
  the maintainer is away.
- **Is someone in your life not a terminal person?** Watch them try Bunny
  and write down every place they stopped. That list is worth more than
  any guess of ours.

## Changing the risky parts

bunny runs as root, and a few places in it can erase the wrong disk, leave a
computer that won't start, or break the way back: picking and confirming
the disk, the `[files]` path checks, boot code and boot menus, rollback, and
the release workflows. [docs/ROOT-PATHS.md](docs/ROOT-PATHS.md#review-gates-the-hotspots)
lists them (the exact files are in `tools/root-paths.list`). A pull request
that changes one of them needs, in the same pull request:

- **a VM test of what happens when it goes wrong**, not only when it works
  (a tool that fails, a full disk, Ctrl+C, answering "no"): a line
  `# failure case: …` in its `tests/vm/<branch>.sh` says which
  ([docs/VM-TESTS.md](docs/VM-TESTS.md));
- **the reviewer checklist**, pasted into the description with each item
  answered in a few words (`tools/root-path-check.sh --checklist` prints it);
- **the label `root-path`** (the check adds it for you when it can).

The **Root paths** check on your pull request tells you, in plain words,
which of these are still missing. These pull requests are read line by line
before they're merged, so they take a little longer: that's the point.

## Your first step

Come say hi on our **[Fluxer server](https://fluxer.gg/lsOH4EAo)** (a chat
app a lot like Discord). Tell us what you'd like to try or help with, and
we'll point you somewhere good to start. You can also open an
[issue](https://github.com/bunny-linux/bunny-linux/issues) for a bug or an
idea; there are templates to help you fill it in. If you've found a **security
problem**, please report it privately instead: [SECURITY.md](SECURITY.md)
says how.

## About AI

Bunny's tool was largely written with AI, and the maintainer is open about
that ([why](README.md#why-im-making-bunny-linux)). You're welcome to use AI in what you
contribute too. Two things we ask: say so in your pull request, and make
sure you understand and have tested what you send. What we'd love most is
people who review, rewrite and make the code their own.

## Who decides

Today one maintainer decides, after talking it over on Fluxer or in an
issue. [GOVERNANCE.md](GOVERNANCE.md) says how that works, what happens if
the maintainer steps away, and how someone becomes a reviewer or
maintainer.

## What to expect

- Everything that changes a system is tested in a virtual machine before
  it's merged, so a pull request can take a few days. That's normal, not a
  "no".
- Feedback is about the change, never about you. If something's unclear,
  ask: there are no silly questions here.
- Be kind. People come to Bunny with all levels of experience, and
  everyone was new once.

Thanks for being here. 🐰
