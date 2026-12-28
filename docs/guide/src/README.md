# Welcome

This is the guide to **Bunny Linux** and its tool, **bunny**. Bunny Linux
is an **alpha** (0.1, December 2026): it works, it's young, and it gets
better with every person who tries it.

It has four parts:

- **Start here**, **Your desktop** and **Everyday tasks** assume you know how
  to use Linux but have never used Gentoo's or NixOS's way of doing things.
  Every page is one task, with commands you can copy. Everyday tasks is
  grouped by job: Software, Keeping it healthy, Hardware, System and
  security, Gentoo's way of building, and More than one computer. In the
  list on the left, the arrow next to a group opens it.
- **Going further** is for when you want to know exactly what bunny does,
  every setting, and how it works underneath: the Reference, and Moving and
  testing.

Words that might be new are explained in the [Glossary](glossary.md).

> **sudo or doas?** Commands in this guide use `sudo`, the Bunny Linux default. If
> your system uses `doas`, type `doas` instead. bunny's own messages always
> use whichever one you have.

> **Bunny Linux is in early development.** It installs from a live USB, in
> the terminal (`bunny install`), to a minimal system with a
> terminal ([Install Bunny Linux](start/installing.md)), and the `bunny` tool
> also works on an existing Gentoo install. Bunny Desktop, the boot
> experience and the installer's finished look come later. Try it in a
> [virtual machine](reference/testing-in-a-vm.md) before using it on a
> computer you care about.

## The short version

```sh
bunny status                  # is everything in order?
bunny search browser          # find something
bunny add firefox             # install it
bunny remove firefox          # remove it
bunny update                  # update everything
bunny rollback list           # see earlier versions of your system
bunny rollback 3              # go back to one
```

Every command that changes your system shows you what it's going to do and
asks first. Every change bunny makes can be undone: it saves your system
first. That covers the system, not your own files: see what a rollback keeps
and throws away in [Undo a change](tasks/undo.md).

## Stuck, or want to talk?

Come say hi on the **[Bunny Linux server on Fluxer](https://fluxer.gg/lsOH4EAo)**,
a chat app a lot like Discord. Ask for help, share your setup, or tell us
which page of this Guide left you guessing. For news and progress, follow
Bunny Linux on [Mastodon](https://mastodon.social/@bunnylinux),
[Bluesky](https://bsky.app/profile/bunnylinux.org) or
[X](https://x.com/bunnylinuxorg).
