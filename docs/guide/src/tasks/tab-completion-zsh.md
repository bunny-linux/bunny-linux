# Finish bunny's commands with Tab (zsh)

*For anyone who uses zsh as their shell and wants Tab to finish bunny
commands. Before this: [Finish bunny's commands with Tab
(bash)](tab-completion.md), which says how to tell which shell you use.
After this: [Check that everything is in order](status.md).*

**Using bash?** → [Finish bunny's commands with Tab (bash)](tab-completion.md).
**Using fish?** → [Finish bunny's commands with Tab (fish)](tab-completion-fish.md).

**What you'll have at the end:** type `bunny gen`, press Tab, and zsh
finishes it to `bunny generations`. `bunny re` and Tab shows `remove`,
`repo` and `report`, each with what it does.

## Turn it on

**On your Bunny system, as your user:**

```sh
cat >> ~/.zshrc <<'EOF'
autoload -Uz compinit && compinit
source <(bunny completions zsh)
EOF
```

**What it does:** adds two lines to the end of `~/.zshrc`, the file zsh
reads each time you open a terminal. It prints nothing. If your `~/.zshrc`
already has a `compinit` line (most zsh setups and frameworks like Oh My
Zsh do), keep just the second line, below that one: running `compinit`
twice only makes the terminal open a little slower.

Then **open a new terminal**.

## Check it worked

In the new terminal, type this, without pressing Enter:

```text
bunny generati
```

and press **Tab**. **What you should see:** the line becomes `bunny
generations `. Press Ctrl+C to clear the line.

## How it works

`compinit` turns on zsh's completion system. `bunny completions zsh`
prints a completion function for bunny, made from bunny's own list of
commands (the one `bunny --help` shows), and ends by telling zsh to use it
for `bunny` (`compdef`). `source <(…)` runs it at each start, so Tab always
knows the commands of the bunny you have now, even after an update.

## What it can't do yet

- **Package names aren't completed yet** (planned) for `bunny add` and
  `bunny remove`; `bunny search` finds them.
- **Generation numbers aren't completed yet** (planned) for `bunny
  rollback`; `bunny generations` lists them.
- **It isn't set up for you yet** (planned): bunny's package will put the
  function where zsh finds it by itself. Until then, the lines above are
  how.

To see whether it's on: `whence -v _bunny` says `_bunny is a shell
function` when it is.

> **If you see this** when you open a terminal:
>
> ```text
> command not found: compdef
> ```
>
> The `source` line runs before `compinit`. Move it below the `compinit`
> line in `~/.zshrc` and open a new terminal.

> **If you see this** when you open a terminal:
>
> ```text
> error: unrecognized subcommand 'completions'
> ```
>
> Your bunny is older than this page (Tab completion came after bunny
> 0.3.0). Update it with `doas bunny update` (or `sudo bunny update`), or
> take the line out of `~/.zshrc` until then.

## Turn it off

Delete the line `source <(bunny completions zsh)` from `~/.zshrc` (keep
`compinit` if anything else uses it) and open a new terminal.

*Last checked with bunny 0.3.0 (a build of `main` with `bunny completions`).*
