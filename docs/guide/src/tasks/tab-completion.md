# Finish bunny's commands with Tab (bash)

*For anyone who types bunny commands in a terminal and wants Tab to finish
them. Before this: [What to do first](../start/after-installing.md). After
this: [Check that everything is in order](status.md).*

**Using zsh?** → [Finish bunny's commands with Tab (zsh)](tab-completion-zsh.md).
**Using fish?** → [Finish bunny's commands with Tab (fish)](tab-completion-fish.md).
Not sure? Bunny Linux uses bash unless you changed it; `echo $SHELL` says
which (`/bin/bash` means this page).

**What you'll have at the end:** type `bunny gen`, press Tab, and bash
finishes it to `bunny generations`. Press Tab twice to see what can come
next: `bunny re` and Tab twice lists `repo`, `remove` and `report`;
`bunny rollback --` and Tab twice lists its options. Package names work too:
`bunny add firefox-b` and Tab becomes `bunny add firefox-bin`.

## Turn it on

**On your Bunny system, as your user** (not root: it's your own shell's
setting):

```sh
echo 'eval "$(bunny completions bash)"' >> ~/.bashrc
```

**What it does:** adds one line to the end of `~/.bashrc`, the file bash
reads each time you open a terminal. It prints nothing.

Then **open a new terminal** (the one you're in has already read
`~/.bashrc`).

## Check it worked

In the new terminal, type this, without pressing Enter:

```text
bunny generati
```

and press **Tab**. **What you should see:** the line becomes `bunny
generations ` (with a space after it). Press Ctrl+C to clear the line.

## Names it knows

| Type this, then Tab (twice for a list) | What Tab offers |
|---|---|
| `bunny add fire` | Every package whose name starts with `fire`, from all the repositories you have. Full names work too: `bunny add www-client/fire`. |
| `bunny remove ` | Only what's in your `bunny.toml`. |
| `bunny rollback ` | The numbers from `bunny generations`, with when each was saved and what it was saved before. |

For `bunny rollback`, Tab twice looks like this:

```text
1  (Dec 30, 10:15 AM, before a switch)
2  (Dec 30, 11:15 AM, before adding tree)
list  (show the saved generations)
```

Type the number you want and press Enter; bunny still shows what it will do
and asks first.

## How it works

`bunny completions bash` prints a script for bash: a small function that
knows every bunny command and option, and a `complete` line telling bash to
ask that function when you press Tab after `bunny`. The line you added runs
it each time a terminal opens (`eval` runs what it prints), which takes a
few milliseconds.

The script is made from bunny's own list of commands, the same one `bunny
--help` shows. Running it at every start, instead of saving it once, means
Tab always knows the commands of the bunny you have now, even after an
update adds new ones.

Package names and generations aren't in the script, because they change. For
those it asks bunny at the moment you press Tab. bunny only reads the package
list on your disk and your config: nothing is changed or sent anywhere, and
it needs no password.

You don't need `app-shells/bash-completion` for this. That package adds Tab
completion for other commands (`rc-service`, `emerge` and many more): see
[Tab completion for commands](choices.md#tab-completion-for-commands).

Run `bunny completions bash` on its own in a terminal and it prints the
script, then a note saying the line above. Through a pipe (as in the line
above), it prints only the script.

## What it can't do

- **Tab only knows how a name starts.** For a word in the middle, or to find
  a program when you don't know its name, use `bunny search`.
- **`bunny add` and Tab with nothing typed yet offers nothing**: Gentoo has
  about 19,000 packages. Type a letter or two first.
- **Names from a repository you haven't downloaded yet** aren't there until
  the switch that adds it.
- **When two packages in your config share a short name**, `bunny remove`
  offers only their full names (`app-admin/pip` and `dev-python/pip`), so you
  don't remove the wrong one.
- **Flatpak apps** (`bunny add --flatpak`) aren't completed.
- **It isn't set up for you yet** (planned): bunny's package will put the
  script where bash finds it by itself, so no line is needed. Until then,
  the line above is how. Once that comes, you can delete the line; leaving
  it in does no harm.
- File names after `--config` and other options that take a file are
  completed by bash as usual.

To see whether it's on in the terminal you're in:

```sh
complete -p bunny
```

prints a line like `complete -o bashdefault -o default -o nosort -F _bunny
bunny` when it's on, and `bash: complete: bunny: no completion
specification` when it isn't.

> **If you see this** when you open a terminal:
>
> ```text
> bash: bunny: command not found
> ```
>
> bash couldn't find bunny when `~/.bashrc` ran, so the line can't work.
> Check `which bunny` in a terminal. If it prints nothing, bunny isn't
> installed for this user: see [Already on Gentoo? Getting
> bunny](../start/getting-bunny.md).

> **If you see this** when you open a terminal:
>
> ```text
> error: unrecognized subcommand 'completions'
> ```
>
> Your bunny is older than this page (Tab completion came after bunny
> 0.3.0). Update it with `doas bunny update` (or `sudo bunny update`), or
> take the line out of `~/.bashrc` until then.

## Turn it off

Open `~/.bashrc` in an editor (`nano ~/.bashrc`), delete the line `eval
"$(bunny completions bash)"`, save, and open a new terminal.

*Last checked with bunny 0.3.0 (a build of `main` with names for Tab).*
