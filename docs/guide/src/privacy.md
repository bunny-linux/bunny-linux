# Privacy: what goes online, and why

*For anyone who wants to know what Bunny Linux and this website send, to whom,
and how to check. It's a plain description, not a legal document.*

**The short version:**

- **bunny has no telemetry.** It sends nothing about you or your computer
  unless you turn that on yourself.
- **It does go online to do its job**, like any distribution: to download
  packages, and to see if there are newer ones. The servers it downloads from
  see your internet address (IP address), as every website does.
- **This website has no tracking**: no analytics, no ads, no cookies of ours.

## What bunny contacts

Only when you run a command that needs it. "Sees" means what the other side
can notice; bunny sends no name, no ID and no list of what's on your computer.

| When | Who it contacts | What they see |
|---|---|---|
| `bunny switch`, `bunny update`, `bunny add` and `bunny plan` | Gentoo's servers and mirrors (run by Gentoo, universities and volunteers), for the package list and the packages | Your IP address, and which files you download |
| A package compiled from its own source | Sometimes the program's own website or GitHub, when Gentoo's mirrors don't have the file | The same |
| Repositories you added (GURU, hyproverlay…), and Bunny's own | Wherever each one is kept, mostly GitHub, Codeberg or Gentoo | The same |
| `bunny repo add` | Gentoo's list of repositories (`api.gentoo.org`) | Your IP address |
| Flatpak apps you listed | Flathub, or the source you chose | Your IP address, and which apps you download |
| `bunny wifi`, after joining | Your network's name lookup (DNS): "where is `distfiles.gentoo.org`?", to see if you're really online | That one question |
| `bunny install` | Gentoo's servers for the system, and a public time server (`pool.ntp.org`) to set the clock | Your IP address, and which files you download |
| A preview bunny (the testing version, `bunny-9999`), on an update | GitHub, to ask for the newest version | Your IP address |
| `bunny publish` | The git repository **you** chose for your config | Your config and `bunny.lock`: your packages, their versions and the USE flags they were built with (some name your processor's features or graphics card). So choose a private one if you want it private |

`bunny status`, `bunny check` and the check at every start only read your own
computer. Their results stay there, unless you turned on `report = "auto"`
(below).

**Programs you install follow their own rules.** Firefox, for example, sends
its makers usage data unless you turn it off, in its settings or with
`use = ["-telemetry"]` for that package ([Finding and using USE
flags](tasks/use-flags.md)).

## Reports, if you choose to send them

[Developer mode](reference/developer-mode.md) is **off** unless you add it to
`bunny.toml`. It has two levels, and they're not the same:

- `report = true` records your bunny commands on your own computer. Nothing
  leaves until you run `bunny report`, which asks first.
- `report = "auto"` also sends a command **by itself** when it fails or shows
  a warning. Turn this on only if you're fine with that.

What to know before you do:

- **Your name, home folder, computer's name and email addresses are swapped
  out first.** That's done by a program, and it can miss things, like a
  private word in a file name, or a name you gave a drive (`bunny disk`
  shows those). `bunny report --dry-run` shows exactly what
  would be sent, and sends nothing.
- **It's sent with your own GitHub account**, so your GitHub name is on it.
- **Who can read it:** reports go to a private GitHub repository. The
  maintainer reads them, with the help of Claude, an AI made by Anthropic,
  which finds and fixes many of the problems. GitHub stores them.
- **To stop:** take the `[dev]` part out of `bunny.toml`. **To have one
  removed:** write to the address at the bottom.

**Preview USBs** (made for testing, with `preview` in the file name) record
their bunny commands, and the welcome says so. Nothing is sent from the USB.
Release USBs record nothing.

## This website and the downloads

- The site and this Guide are plain pages on **GitHub Pages**. GitHub writes
  down visitors' IP addresses for security, whether you have a GitHub account
  or not ([GitHub's explanation](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages#data-collection)).
  We never get to see them.
- The address `bunnylinux.org` is looked up through **Cloudflare**. It only
  says where the site is; the pages don't pass through it.
- **Fonts, pictures and the search** come from the site itself. What you
  search for in the Guide stays in your browser.
- The Guide remembers your colour theme, and whether the menu is open, **in
  your browser**. It's never sent.
- **Downloads** of the ISO come from GitHub. GitHub shows us totals, such as
  how many times a file was downloaded and how many people looked at the
  project's page there. Not who.

## Talking to us

- **GitHub issues are public**, and stay public. Take passwords and personal
  things out of what you paste.
- **Fluxer, Mastodon, Bluesky and X** are run by others, with their own rules.
- **Email** to `hello@bunnylinux.org` is kept in a mailbox at Tuta, a provider
  that encrypts it. It's used to answer you, and for nothing else.

We don't sell or share anything about you. There's nothing to sell.

## Check it yourself

- bunny's code is public, and so is the history of this page:
  [github.com/bunny-linux/bunny-linux](https://github.com/bunny-linux/bunny-linux).
- `grep -A3 '^\[dev\]' /etc/bunny/bunny.toml` shows whether developer mode is
  on. **You should see** nothing at all if it's off.
- Your browser's developer tools (F12, the "Network" tab) show everything this
  page loads.

Something here that isn't true, or a question about your data? Write to
`hello@bunnylinux.org`, or
[open an issue](https://github.com/bunny-linux/bunny-linux/issues) if it can
be public. If this page and what bunny does ever differ, that's a bug.

Last checked with bunny 0.3.0, on December 28, 2026.
