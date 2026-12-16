# How Bunny Linux is run

Short and plain, because the project is small. This page will change as
more people join.

## Today

- **One maintainer decides:** sudonikki. Decisions are talked over first,
  on the [Fluxer server](https://fluxer.gg/lsOH4EAo) or in a
  [GitHub issue](https://github.com/bunny-linux/bunny-linux/issues), and the
  ones that stick are written down in [docs/DESIGN.md](docs/DESIGN.md) and
  the [roadmap](docs/ROADMAP.md).
- **AI-assisted code is reviewed by testing it.** Much of bunny is written
  with AI help (the [README](README.md#about-ai) says why). Nothing is
  merged until the maintainer has tried it in the test VM, following the
  "How to test in the VM" steps every pull request ends with. Changes that
  touch real hardware are also tried on real computers
  ([Tested on](docs/guide/src/reference/tested-hardware.md)).
- **Releases** follow a two-week cycle: a week of merging, a week of fixes
  only, then a release. [docs/RELEASING.md](docs/RELEASING.md) has the steps.

## If the maintainer steps away

A project with one person holding every key stops when that person does.
So each of these should have **a second trusted person with access**:

| What | Second person |
|---|---|
| The GitHub organization (`bunny-linux`) | Planned, looking for people |
| Release signing keys (when they exist) | Planned, looking for people |
| The website's domain (when it's bought) | Planned, looking for people |
| The Fluxer server | Planned, looking for people |

Until then, everything is open source under the GPL-3.0 (the ebuilds under
GPL-2), so anyone can carry it on from a fork.

## Becoming a reviewer or maintainer

There's no form. It goes like this:

1. **Take part for a while.** Try Bunny on your computer, answer questions
   on Fluxer, improve the Guide, send pull requests.
2. **Review.** Anyone can review a pull request: read it, run its "How to
   test in the VM" steps, and say what you saw. Reviews from people who
   tested a change count for a lot. [docs/ROOT-PATHS.md](docs/ROOT-PATHS.md)
   is the map of the code that changes a system as root, the most
   important part to review. Pull requests labelled `root-path` change
   its hotspots (the disk, boot, rollback, releases): they come with a
   test of the failure case and an answered checklist, and they're where a
   second, human review helps most. Today the maintainer and the morning
   review read them line by line; a volunteer reviewer joins that as soon
   as there is one.
3. **Be asked.** After a few months of good reviews, the maintainer asks
   whether you'd like to be a **reviewer** (your approval is part of what a
   change needs to be merged) and, later, a **maintainer** (you can merge,
   and you might hold one of the keys above).

What a reviewer or maintainer needs most isn't a lot of code. It's care:
testing what you approve, being kind in reviews, and saying "I don't know"
when you don't.

Want to help with this? Say hi on [Fluxer](https://fluxer.gg/lsOH4EAo).
