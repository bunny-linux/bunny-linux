# Choose your Firefox

*For anyone with a desktop who wants Firefox. Before this: a working
desktop, and [Install a program](install.md). After this: [Update your
system](update.md).*

**What you'll have at the end:** the Firefox that suits you, and you'll know
what the other one does differently.

To turn off its telemetry, sponsored shortcuts and AI features afterwards:
[Quieter Firefox](quieter-firefox.md).

Gentoo has two kinds of Firefox. You can only have one of the two from the
same package at a time.

| | **Newest** (`rapid`) | **Long-term** (`esr`) |
|---|---|---|
| New features | Every few weeks | About once a year |
| Security fixes | Yes | Yes |
| Other fixes | As soon as they're ready | Many only arrive with the next yearly version |
| Pick it if | It's your everyday computer: **we recommend this one** | You want it to change as little as possible |

`rapid` and `esr` are Gentoo's names for them. You put the one you want
after a colon: `www-client/firefox-bin:rapid`. (That's a
[slot](../glossary.md#slot).) ESR is Mozilla's own name: Extended Support
Release.

If you only write `bunny add firefox`, you get the **long-term** one, because
Gentoo still marks the newest as "testing" there.

- [The newest, ready-made](#the-newest-ready-made): recommended, takes minutes
- [The newest, compiled on your computer](#the-newest-compiled-on-your-computer): takes hours
- [The long-term one](#the-long-term-one)
- [You have the long-term one and want the newest](#you-have-the-long-term-one-and-want-the-newest)

## The newest, ready-made

This is Mozilla's own download, packaged by Gentoo. Nothing is compiled.

```sh
bunny add www-client/firefox-bin:rapid
```

**Check it worked:**

```sh
firefox-bin --version
```

You should see `Mozilla Firefox` and a number of 154 or higher, without
`esr` behind it. In your launcher it's called Firefox.

## The newest, compiled on your computer

Pick this if you want to change Firefox's [USE flags](use-flags.md). It takes
hours, and again every time you update to a newer version, which can be every
few weeks. If that's not worth it to you, take the ready-made one above.

Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

(Or `doas nano …` if you chose doas at install.) Add this line to `packages`:

```toml
    "www-client/firefox:rapid",
```

Gentoo marks this version as "testing", so allow that for Firefox only. Put
this at the end of the file. If there's a `[pkg."www-client/firefox"]` section
already, add only the `keywords` line to it:

```toml
[pkg."www-client/firefox"]
keywords = ["~amd64"]
```

Save with Ctrl+O and Enter, close with Ctrl+X, then:

```sh
bunny switch
```

**Check it worked:** `firefox --version` shows 154 or higher, without `esr`.

## The long-term one

```sh
bunny add www-client/firefox:esr
```

**Check it worked:** `firefox --version` ends in `esr`, like `153.9.0esr`.

> **Your volume for Firefox jumps back to 100%** (or to another number) when
> a video starts, or when you skip in one. With the long-term version 153, a
> web page can move Firefox's slider in your sound settings. We saw it on a
> laptop with 153, and not on a computer with 162.
> [Mozilla fixed it](https://bugzilla.mozilla.org/show_bug.cgi?id=1422637) in
> version 154, so the next long-term version should have the fix too. Until
> then, take the newest one, or set the volume in the video itself.

## You have the long-term one and want the newest

> **Warning: this goes one way.** Once the newest Firefox has opened your
> bookmarks, passwords and settings, an older one may refuse to open them.
> `bunny rollback` brings back the old Firefox, but not the old bookmarks: they're
> in your home folder. To be able to go back, close Firefox and make a copy
> first. They're in `~/.mozilla`, or in `~/.config/mozilla` on newer installs:
>
> ```sh
> cp -a ~/.mozilla ~/mozilla-copy
> ```

**To the newest, compiled.** In `/etc/bunny/bunny.toml`, change the line
`"www-client/firefox"` in `packages` to `"www-client/firefox:rapid"`, add the
`keywords` line [from above](#the-newest-compiled-on-your-computer), and run
`bunny switch`.

bunny stops once to ask, because `bunny.lock` keeps every program at the
version you have:

```text
✗ bunny.lock is holding back firefox rapid.
```

Pick the answer that starts with **Let firefox rapid in**. It says "beside
firefox esr", but these two can't be installed together, so the newest takes
the place of the long-term one. Your bookmarks and passwords stay.

**To the newest, ready-made.** Add the new one, check that it starts, then
take the old one out:

```sh
bunny add www-client/firefox-bin:rapid
```

```sh
bunny remove www-client/firefox
```

It's a separate package, so bunny doesn't ask about the lock.

> **It opens without your bookmarks?** Firefox keeps a separate profile (your
> bookmarks, passwords and settings) for each copy on a computer. Nothing is
> lost: type `about:profiles` in the address bar, find your old one, and press
> **Set as default profile**. Then close Firefox and open it again.

## What this can't do

- **Both kinds side by side** from the same package. For trying the other one
  out next to yours, use the [Flatpak](flatpak.md) (`org.mozilla.firefox`): it
  has its own bookmarks and settings.
- **Remember a volume for each tab.** Your sound settings have one slider for
  all of Firefox. For one tab, use the slider in the video.

*Last checked with bunny 0.3.0.*
