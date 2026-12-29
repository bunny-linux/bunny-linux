//! `bunny completions`: the script a shell needs so that pressing Tab
//! finishes bunny's commands and options.
//!
//! The script is made by `clap_complete` from bunny's own list of commands,
//! the same list `bunny --help` prints, so a new command or option completes
//! as soon as it exists. Nothing here is written by hand per command.

use std::io::Write;

/// The shells bunny makes a completion script for. Only these three:
/// they're the ones the VM test and the Guide cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

impl Shell {
    fn clap_shell(self) -> clap_complete::Shell {
        match self {
            Shell::Bash => clap_complete::Shell::Bash,
            Shell::Zsh => clap_complete::Shell::Zsh,
            Shell::Fish => clap_complete::Shell::Fish,
        }
    }

    /// The line that turns the script on, and the file it goes in. Running
    /// bunny from the shell's start-up file (instead of saving the script
    /// once) means the completions are always those of the bunny you have,
    /// even after an update adds a command.
    pub fn how_to_turn_on(self) -> &'static str {
        match self {
            Shell::Bash => {
                "That's the script bash needs for Tab completion. To turn it on, add this line to ~/.bashrc:\n\
                 \x20 eval \"$(bunny completions bash)\"\n\
                 then open a new terminal."
            }
            Shell::Zsh => {
                "That's the script zsh needs for Tab completion. To turn it on, add these lines to ~/.zshrc:\n\
                 \x20 autoload -Uz compinit && compinit\n\
                 \x20 source <(bunny completions zsh)\n\
                 then open a new terminal."
            }
            Shell::Fish => {
                "That's the script fish needs for Tab completion. To turn it on, add this line to ~/.config/fish/config.fish:\n\
                 \x20 bunny completions fish | source\n\
                 then open a new terminal."
            }
        }
    }
}

/// Writes the completion script for `shell`, made from `command` (bunny's
/// whole command list), to `out`.
pub fn write(shell: Shell, command: clap::Command, out: &mut dyn Write) {
    let mut visible = without_hidden(&command);
    clap_complete::generate(shell.clap_shell(), &mut visible, "bunny", out);
}

/// A copy of `command` without its hidden options and commands.
///
/// clap_complete completes hidden options too, and bunny's hidden ones
/// are for bunny itself (`--in-session`, `--elevated`) or for tests
/// (`--lsblk`): Tab shouldn't offer them. clap can't remove an option from
/// a command, so this builds the command again from the visible parts.
fn without_hidden(command: &clap::Command) -> clap::Command {
    let mut copy = clap::Command::new(command.get_name().to_owned())
        .visible_aliases(command.get_visible_aliases().map(str::to_owned))
        .args(
            command
                .get_arguments()
                .filter(|a| !a.is_hide_set())
                .cloned(),
        )
        .subcommand_required(command.is_subcommand_required_set());
    if let Some(about) = command.get_about() {
        copy = copy.about(about.clone());
    }
    if let Some(version) = command.get_version() {
        copy = copy.version(version.to_owned());
    }
    for sub in command.get_subcommands().filter(|s| !s.is_hide_set()) {
        copy = copy.subcommand(without_hidden(sub));
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small stand-in for bunny's command list, with a hidden option
    /// like bunny's `--in-session`.
    fn command() -> clap::Command {
        clap::Command::new("bunny")
            .arg(
                clap::Arg::new("in-session")
                    .long("in-session")
                    .hide(true)
                    .action(clap::ArgAction::SetTrue),
            )
            .subcommand(clap::Command::new("status").arg(clap::Arg::new("root").long("root")))
            .subcommand(clap::Command::new("rollback"))
    }

    fn script(shell: Shell) -> String {
        let mut out = Vec::new();
        write(shell, command(), &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn every_shell_gets_the_commands_and_their_options() {
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
            let text = script(shell);
            assert!(text.contains("status"), "{shell:?}: no status");
            assert!(text.contains("rollback"), "{shell:?}: no rollback");
            assert!(text.contains("root"), "{shell:?}: no --root");
        }
    }

    #[test]
    fn hidden_options_are_left_out() {
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
            assert!(!script(shell).contains("in-session"), "{shell:?}");
        }
    }

    #[test]
    fn each_script_registers_itself_for_bunny() {
        assert!(script(Shell::Bash).contains("complete -F _bunny"));
        assert!(script(Shell::Zsh).contains("compdef _bunny bunny"));
        assert!(script(Shell::Fish).contains("complete -c bunny"));
    }

    #[test]
    fn each_note_names_its_own_file_and_line() {
        assert!(Shell::Bash
            .how_to_turn_on()
            .contains("~/.bashrc:\n  eval \"$(bunny completions bash)\""));
        assert!(Shell::Zsh.how_to_turn_on().contains(
            "~/.zshrc:\n  autoload -Uz compinit && compinit\n  source <(bunny completions zsh)"
        ));
        assert!(Shell::Fish
            .how_to_turn_on()
            .contains("config.fish:\n  bunny completions fish | source"));
    }
}
