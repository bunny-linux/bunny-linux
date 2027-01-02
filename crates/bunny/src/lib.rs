//! bunny: declarative, reproducible system management for Bunny Linux.
//!
//! The whole command is in this library; `main.rs` only calls [`main`].
//! It's a library so that the fuzzer (`crates/bunny/fuzz/`, which can only
//! call a library) can read configs the way `bunny check` does: see
//! [`config_fuzz`].

mod applied;
mod apply;
mod atomic;
mod backup;
mod boot;
mod boot_check;
mod boot_log;
mod bunny_copy;
mod commands;
mod completions;
mod config;
pub mod config_fuzz;
mod config_repo;
mod config_updates;
mod console_font;
mod dark;
mod desktop;
mod dev;
mod diff;
mod disk_use;
mod disk_view;
mod disks;
mod earlier;
mod edit;
mod emerge;
mod explain;
mod files;
mod finish_undo;
mod firewall;
mod flatpak;
mod glsa;
mod hardware;
mod helper;
mod import;
mod init;
mod install;
mod interrupt;
mod joined_drives;
mod keep_going;
mod kernels;
mod last_start;
mod lines_to_write;
mod live_bunny;
mod lock;
mod lock_flags;
mod lock_hold;
mod make_conf;
mod microcode;
mod network;
mod notes;
mod overlays;
mod place;
mod plan;
mod portage;
mod profile;
mod progress;
mod psf;
mod repo;
mod restart;
mod rollback;
mod secureboot;
mod security;
mod space;
mod status;
mod sync;
mod tab_names;
mod toml_help;
mod udev_ready;
mod unfinished;
mod use_check;
mod wifi;
mod wifi_online;
mod words;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
use clap::{CommandFactory, Parser, Subcommand};

use crate::commands::{
    add_cmd, add_flatpak_cmd, clean_cmd, diff_cmd, explain_cmd, generations, lock_cmd, remove_cmd,
    report, report_problems, rollback_cmd, runner_for, search_cmd, switch, update_cmd,
};
use crate::config::Config;

#[derive(Parser)]
#[command(
    name = "bunny",
    version,
    about = "Manage your whole system from one config file"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    /// Show emerge's full output as it runs (instead of a summary and progress line)
    #[arg(short, long, global = true)]
    verbose: bool,
    /// Set by bunny itself when it re-runs a command that's already being
    /// recorded (developer mode), so it isn't recorded twice.
    #[arg(long, global = true, hide = true)]
    in_session: bool,
    /// Set by bunny itself when it re-runs a command through sudo or doas,
    /// so a failure as root can be told apart from sudo or doas refusing.
    #[arg(long, global = true, hide = true)]
    elevated: bool,
}

/// Where bunny looks for its config unless told otherwise.
const DEFAULT_CONFIG: &str = "/etc/bunny/bunny.toml";

/// `--verbose`, for every command that runs emerge.
static VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Subcommand)]
enum SecureBootAction {
    /// Put your own Secure Boot keys into the firmware (it must be in Setup
    /// Mode; shows what it will do and asks first)
    Enroll {
        /// Don't ask first
        #[arg(long)]
        yes: bool,
        /// System root whose keys to enroll (for testing; the firmware is
        /// always this computer's)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
}

#[derive(Subcommand)]
enum RepoAction {
    /// Add a repository from Gentoo's list to your config and download it (shows the changes and asks first)
    Add {
        /// The repository's name in Gentoo's list, e.g. guru or hyproverlay
        name: String,
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before applying
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Show the repositories in your config, and whether each is downloaded (changes nothing)
    List {
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Take a repository out of your config (shows the changes and asks first)
    Remove {
        /// The repository's name, e.g. guru
        name: String,
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before applying
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
}

#[derive(Subcommand)]
// Parsed once at start-up; boxing `install`'s options would only add noise.
#[allow(clippy::large_enum_variant)]
enum Command {
    /// Show at a glance whether everything is in order (changes nothing)
    Status {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root to look at (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
        /// Exit with code 1 if anything needs a look (for scripts and scheduled checks)
        #[arg(long)]
        check: bool,
    },
    /// Check bunny.toml for mistakes and explain how to fix them
    Check {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
    },
    /// Show what would change to make this system match the config (changes nothing)
    Plan {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root to compare against (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Suggest a [hardware] block (graphics cards, CPU features) for this computer (changes nothing)
    Hardware {
        /// System root to look at (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Show the drives in this computer: what's on each and how full it is (only --use changes anything)
    Disk {
        /// Also show each part's device name (/dev/sda1), format and folders
        #[arg(long)]
        devices: bool,
        /// Open a drive that has files on it already, in a folder of its own. Erases nothing.
        /// DRIVE is its name or device name; without one, bunny asks
        #[arg(long = "use", value_name = "DRIVE", num_args = 0..=1, conflicts_with = "devices")]
        open: Option<Option<String>>,
        /// With --use: open it without asking
        #[arg(long, requires = "open")]
        yes: bool,
        /// With --use: the system to work on (for testing; commands are printed, not run)
        #[arg(long, default_value = "/", requires = "open")]
        root: PathBuf,
        /// Read the list of drives from this file instead of lsblk (for testing)
        #[arg(long, hide = true)]
        lsblk: Option<PathBuf>,
    },
    /// Run bunny's Portage helper directly and print its JSON (for checks and debugging)
    #[command(hide = true)]
    Helper {
        /// What to ask, e.g. `plan app-misc/tmux`
        args: Vec<String>,
    },
    /// Show your config and your system side by side, and how to fix each difference (changes nothing)
    Diff {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root to compare against (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Make this system match the config (shows the changes and asks first)
    #[command(visible_alias = "apply")]
    Switch {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before applying or installing (removing packages always asks)
        #[arg(short, long)]
        yes: bool,
        /// System root to change. Anything but / only writes files and prints
        /// the commands it would run (for testing on a fake system).
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// List the saved generations you can roll back to
    Generations {
        /// System root (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Make bunny's console font: kbd's eurlatgr with a real ⚠ (used by the
    /// live USB, `bunny install` and a switch)
    #[command(hide = true)]
    MakeConsoleFont {
        /// kbd's font (`.psfu`, or `.psfu.gz`)
        from: PathBuf,
        /// Where to write bunny's copy
        to: PathBuf,
    },
    /// Check what went wrong at this start and write it to
    /// /var/log/bunny/boot-check.log (run by the bunny-boot-check service
    /// after every start)
    #[command(hide = true)]
    BootCheck {
        /// Print nothing (the log has it)
        #[arg(long)]
        quiet: bool,
        /// The computer just woke from sleep (elogind's sleep hook says so)
        #[arg(long)]
        after_sleep: bool,
        /// Path to the config (for developer mode)
        #[arg(long, default_value = DEFAULT_CONFIG)]
        config: PathBuf,
        /// System root (for testing on a fake system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
        /// Send this kept recording (bunny starts itself with this)
        #[arg(long, hide = true)]
        send: Option<PathBuf>,
    },
    /// Finish an undo from the boot menu: put /boot's kernel back (run at start-up)
    #[command(hide = true)]
    FinishUndo {
        /// Say nothing when there's nothing to do
        #[arg(long)]
        quiet: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Rewrite Limine's boot menu from /boot's kernels and bunny.toml (run
    /// after each kernel install by /etc/kernel/postinst.d)
    #[command(hide = true)]
    BootMenu {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root (for testing on a fake system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Back up the files in /home and your bunny config to another drive, next to what's already on it (nothing is formatted)
    Backup {
        /// The folder where the drive is mounted, like /mnt/backup. Without it: the drive named in the config (`drive` under [backup]), which bunny finds and mounts by itself
        folder: Option<PathBuf>,
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before the first backup to a drive, or before restoring
        #[arg(short, long)]
        yes: bool,
        /// Run by the bunny-backup service: a backup whenever it's time for one and the drive is there, until it's stopped
        #[arg(long, hide = true, conflicts_with_all = ["folder", "yes", "restore"])]
        keep_going: bool,
        /// The other way round: copy all the files a backup has from /home to a new folder in your home folder. Your own files stay as they are
        #[arg(long)]
        restore: bool,
        /// With --restore: the new folder's name (usually the computer's name and the backup's date)
        #[arg(long, value_name = "NAME", requires = "restore")]
        name: Option<String>,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Earlier versions of a file or folder in /home: list them, or bring one back as a copy next to it (changes nothing else)
    Rewind {
        /// The file or folder (one you deleted works too). Without it: how many earlier versions there are
        path: Option<PathBuf>,
        /// Bring back this one (its number in the list) as a copy next to it; yours stays as it is
        #[arg(long, value_name = "NUMBER", requires = "path")]
        restore: Option<usize>,
        /// Take one now (and thin out the old ones), as the service does every hour
        #[arg(long, conflicts_with_all = ["path", "restore"])]
        now: bool,
        /// Run by the bunny-earlier-versions service: one every hour, until it's stopped
        #[arg(long, hide = true, conflicts_with_all = ["path", "restore", "now"])]
        keep_taking: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Put the system back to a saved generation (the latest one if no name is given)
    Rollback {
        /// Number or name from `bunny generations`, or `list` to show them
        name: Option<String>,
        /// Don't ask first
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Remove old generations and leftovers from rollbacks (shows them and asks first)
    Clean {
        /// How many of the newest generations to keep
        #[arg(long, default_value_t = 5)]
        keep: usize,
        /// Don't ask first
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Sync the package tree, update everything, and record the new versions in bunny.lock
    Update {
        /// Path to the config
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask first (removing packages always asks)
        #[arg(short, long)]
        yes: bool,
        /// Sync the package tree even if it was synced less than a day ago
        #[arg(long)]
        sync: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Join a Wi-Fi network: pick it from a list, type the password
    Wifi {
        /// Path to the config (to offer starting iwd at boot)
        #[arg(long, default_value = DEFAULT_CONFIG)]
        config: PathBuf,
        /// System root (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Find packages by name or description
    Search {
        /// What to look for, e.g. "browser" or "firefox"
        #[arg(required = true)]
        query: Vec<String>,
        /// System root (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Add, list or remove package repositories (GURU, hyproverlay, …)
    Repo {
        #[command(subcommand)]
        action: RepoAction,
    },
    /// Secure Boot with your own keys (`[boot] secure_boot = true` makes
    /// and signs with them)
    SecureBoot {
        #[command(subcommand)]
        action: SecureBootAction,
    },
    /// Add packages to your config and install them (shows the changes and asks first)
    Add {
        /// Package names, short (firefox) or full (www-client/firefox); with
        /// --flatpak, Flatpak app IDs (org.videolan.VLC)
        #[arg(required = true)]
        names: Vec<String>,
        /// Add Flatpak apps to [flatpak] apps instead of packages (an app
        /// you already installed is kept as it is)
        #[arg(long)]
        flatpak: bool,
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before applying or installing
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Remove packages from your config and the system (shows the changes and asks first)
    Remove {
        /// Package names, short (firefox) or full (www-client/firefox)
        #[arg(required = true)]
        names: Vec<String>,
        /// Path to the config
        #[arg(long, default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// Don't ask before applying (removing packages from the system always asks)
        #[arg(short, long)]
        yes: bool,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Explain an emerge message in plain English (paste it in, or give a file)
    Explain {
        /// A file with emerge's output. Without it, paste the message and press Ctrl+D.
        file: Option<PathBuf>,
    },
    /// Record the exact versions installed now in bunny.lock, next to the config
    Lock {
        /// Path to the config (the lock is written next to it)
        #[arg(default_value = "/etc/bunny/bunny.toml")]
        config: PathBuf,
        /// System root to read (for testing against another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Send recorded commands to the reports repository (developer mode)
    Report {
        /// Show what would be sent, without sending it
        #[arg(long)]
        dry_run: bool,
        /// Don't ask before sending
        #[arg(short, long)]
        yes: bool,
        #[arg(default_value = DEFAULT_CONFIG)]
        config: PathBuf,
    },
    /// Send your config folder (/etc/bunny) to a private GitHub repository, with your own GitHub sign-in (shows what it will do and asks first)
    Publish {
        /// The GitHub repository: a name (my-system, the default) or you/my-system
        repo: Option<String>,
        /// Don't ask first
        #[arg(short, long)]
        yes: bool,
        /// Show what it would do, without changing or sending anything
        #[arg(long)]
        dry_run: bool,
        /// Path to the config (its folder is what's sent)
        #[arg(long, default_value = DEFAULT_CONFIG)]
        config: PathBuf,
        /// System root (for testing on a fake system; commands are only printed)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
    /// Install Bunny Linux on this computer, from the live USB (erases a disk; shows exactly what first)
    Install {
        /// The disk to install on, e.g. /dev/nvme0n1 (asks if not given)
        #[arg(long)]
        disk: Option<String>,
        /// Don't encrypt the disk
        #[arg(long)]
        no_encrypt: bool,
        /// Size of the EFI partition (default 2G)
        #[arg(long, value_name = "SIZE")]
        efi_size: Option<String>,
        /// Also make a swap file on disk of this size, e.g. 8G (default: none)
        #[arg(long, value_name = "SIZE")]
        swap: Option<String>,
        /// No compressed swap in memory (zram, on by default)
        #[arg(long)]
        no_zram: bool,
        /// Set up hibernation (a swapfile as big as your memory, unless --swap says otherwise)
        #[arg(long)]
        hibernate: bool,
        /// Use a second disk, all of it, for /home
        #[arg(long, value_name = "DISK")]
        home_disk: Option<String>,
        /// Start the SSH server at boot
        #[arg(long)]
        ssh: bool,
        /// Change the starter config before anything is installed (with your own --config: before it's applied)
        #[arg(long)]
        edit: bool,
        /// Install from your own config: a bunny.toml, or a git repository (github:you/my-system)
        #[arg(long, value_name = "FILE OR REPO")]
        config: Option<String>,
        /// Show each step and what it does, without erasing or changing anything (with --verbose: every command)
        #[arg(long)]
        dry_run: bool,
        /// Take the recommended setup without asking (encrypted, zram swap)
        #[arg(long)]
        recommended: bool,
        /// Your user name (asks if not given)
        #[arg(long, value_name = "NAME")]
        user: Option<String>,
        /// A name for this computer (asks if not given)
        #[arg(long, value_name = "NAME")]
        hostname: Option<String>,
        /// Time zone, like America/Toronto (asks if not given)
        #[arg(long, value_name = "ZONE")]
        timezone: Option<String>,
        /// Keyboard layout, like us or de (asks if not given)
        #[arg(long, value_name = "LAYOUT")]
        keymap: Option<String>,
        /// Which licences to accept: free (free software only), firmware (free software and firmware, recommended) or all (asks if not given)
        #[arg(long, value_enum, value_name = "WHICH")]
        licenses: Option<install::software::Licences>,
        /// Compile everything on this computer, tuned to its CPU, instead of downloading ready-made programs (asks if not given)
        #[arg(long)]
        compile_all: bool,
        /// The boot menu: grub (the default) or limine (small and fast). Chosen once, at install
        #[arg(long, value_enum, value_name = "MENU")]
        loader: Option<boot::Loader>,
        /// Write a config to change by hand first, without touching any disk; then install with --config FILE
        #[arg(long, value_name = "FILE", conflicts_with_all = ["config", "mounted", "list_disks"])]
        new_config: Option<std::path::PathBuf>,
        /// The editor for --new-config and --edit (default: $EDITOR, else nano)
        #[arg(long, value_enum)]
        editor: Option<install::first_config::Editor>,
        /// Read the password from standard input (one line) instead of asking
        #[arg(long)]
        password_stdin: bool,
        /// Don't ask to type the disk's name to confirm (needs --disk)
        #[arg(long, requires = "disk")]
        yes: bool,
        /// Print the disks as JSON and stop (for the graphical installer)
        #[arg(long)]
        list_disks: bool,
        /// Read the list of disks from this file (lsblk --json output) instead of lsblk
        #[arg(long, hide = true)]
        lsblk: Option<PathBuf>,
        /// Install onto partitions you made and mounted here yourself (nothing is erased)
        #[arg(long, value_name = "FOLDER",
              conflicts_with_all = ["disk", "no_encrypt", "efi_size", "swap", "no_zram", "hibernate", "home_disk"])]
        mounted: Option<PathBuf>,
        /// Read what's mounted from this file (findmnt --json output) instead of findmnt
        #[arg(long, hide = true)]
        findmnt: Option<PathBuf>,
    },
    /// Print the script your shell needs so Tab finishes bunny's commands and options
    Completions {
        /// Your shell: bash, zsh or fish
        #[arg(value_enum)]
        shell: completions::Shell,
    },
    /// Package names and generations for Tab, asked by the script above
    #[command(hide = true)]
    TabNames {
        /// The words after "bunny", up to the one Tab was pressed on
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        words: Vec<String>,
    },
    /// Write a bunny.toml that describes this system as it is now (changes nothing)
    Import {
        /// Save to this file instead of printing it
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Overwrite the output file if it already exists
        #[arg(long)]
        force: bool,
        /// System root to read (for importing another system)
        #[arg(long, default_value = "/")]
        root: PathBuf,
    },
}

/// Everything `bunny` does, from reading its arguments to its exit code.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    interrupt::install();
    VERBOSE.store(cli.verbose, std::sync::atomic::Ordering::Relaxed);
    let elevated = cli.elevated;
    if let Some(code) = dev::record_if_on(Path::new(DEFAULT_CONFIG), cli.in_session) {
        return commands::elevated_exit(code, elevated);
    }
    let code = match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{}", progress::say(&format!("✗ {err}")));
            for cause in err.chain().skip(1) {
                eprintln!("{}", progress::say(&format!("  {cause}")));
            }
            ExitCode::FAILURE
        }
    };
    commands::elevated_exit(code, elevated)
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    match cli.command {
        Command::Report {
            dry_run,
            yes,
            config,
        } => report(&config, dry_run, yes),
        Command::Publish {
            repo,
            yes,
            dry_run,
            config,
            root,
        } => commands::publish(&config, repo.as_deref(), yes, dry_run, &root),
        Command::Check { config } => {
            let cfg = Config::load(&config)?;
            // Names that don't exist are checked after the config's own
            // problems, so "looks good" never sits above a ✗.
            if cfg.problems().is_empty() {
                if let Some(note) = commands::unknown_packages_note(&cfg, Path::new("/")) {
                    eprint!("{note}");
                    return Ok(ExitCode::FAILURE);
                }
            }
            let result = report_problems(&cfg, &config);
            // Flags that do nothing are a warning: the config still works.
            let unknown = use_check::unknown_flags(&cfg, Path::new("/"));
            let decided = use_check::decided_flags(&cfg, runner_for(true).as_mut());
            for note in [use_check::note(&unknown), use_check::decided_note(&decided)]
                .into_iter()
                .flatten()
            {
                eprint!("\n{note}");
            }
            Ok(result)
        }
        Command::Plan { config, root } => {
            let cfg = Config::load(&config)?;
            if report_problems(&cfg, &config) != ExitCode::SUCCESS {
                eprintln!("Fix these first, then run `bunny plan` again.");
                return Ok(ExitCode::FAILURE);
            }
            let mut plan = plan::make(&cfg, &root)?;
            let mut runner = runner_for(root == Path::new("/"));
            plan.decided_flags = use_check::decided_flags(&cfg, runner.as_mut());
            print!("{}", progress::say(&plan.render()));
            let lock_path = lock::path_for(&config);
            if lock_path.exists() {
                let locked = lock::load(&lock_path)?;
                let now = lock::from_system(&root)?;
                println!();
                print!("{}", lock::compare(&locked, &now).render());
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Status {
            config,
            root,
            check,
        } => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let status = status::gather(&config, &root, now);
            print!("{}", status.render());
            let disk = space::check(&root);
            if let Some(warning) = &disk {
                println!("\n{}", progress::say(warning));
            }
            Ok(if check && (!status.all_good() || disk.is_some()) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
        Command::Diff { config, root } => diff_cmd(&config, &root),
        Command::Hardware { root } => commands::hardware_cmd(&root),
        Command::Disk {
            open: Some(drive),
            yes,
            root,
            lsblk,
            ..
        } => disk_use::command(&disk_use::Options {
            drive: drive.as_deref(),
            yes,
            root: &root,
            lsblk: lsblk.as_deref(),
        }),
        Command::Disk { devices, lsblk, .. } => disk_view::command(devices, lsblk.as_deref()),
        Command::BootCheck {
            quiet,
            after_sleep,
            config,
            root,
            send,
        } => boot_check::command(&config, &root, quiet, after_sleep, send.as_deref()),
        Command::Helper { args } => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let cmd = helper::command(&args);
            let status = std::process::Command::new(&cmd[0])
                .args(&cmd[1..])
                .status()
                .context("Couldn't start python3, which the Portage helper needs")?;
            Ok(if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Command::Switch { config, yes, root } => switch(&config, yes, &root),
        Command::Generations { root } => generations(&root),
        Command::Rollback { name, yes, root } => rollback_cmd(name, yes, &root),
        Command::Backup {
            folder,
            config,
            yes,
            keep_going,
            restore,
            name,
            root,
        } => {
            if restore {
                let wanted = commands::Wanted {
                    name: name.as_deref(),
                    yes,
                };
                commands::restore_cmd(folder.as_deref(), &wanted, &config, &root)
            } else {
                commands::backup_cmd(folder.as_deref(), &config, yes, keep_going, &root)
            }
        }
        Command::Rewind {
            path,
            restore,
            now,
            keep_taking,
            root,
        } => commands::rewind_cmd(path.as_deref(), restore, now, keep_taking, &root),
        Command::FinishUndo { quiet, root } => commands::finish_undo_cmd(quiet, &root),
        Command::BootMenu { config, root } => commands::boot_menu_cmd(&config, &root),
        Command::MakeConsoleFont { from, to } => {
            console_font::make(&from, &to)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Clean { keep, yes, root } => clean_cmd(keep, yes, &root),
        Command::Lock { config, root } => lock_cmd(&config, &root),
        Command::Explain { file } => explain_cmd(file.as_deref()),
        Command::Search { query, root } => search_cmd(&query.join(" "), &root),
        Command::Wifi { config, root } => commands::wifi_cmd(&config, &root),
        Command::SecureBoot { action } => match action {
            SecureBootAction::Enroll { yes, root } => commands::enroll_cmd(yes, &root),
        },
        Command::Repo { action } => match action {
            RepoAction::Add {
                name,
                config,
                yes,
                root,
            } => {
                words::set_again(format!("bunny repo add {name}"));
                commands::repo_add(&name, &config, yes, &root)
            }
            RepoAction::List { config, root } => commands::repo_list(&config, &root),
            RepoAction::Remove {
                name,
                config,
                yes,
                root,
            } => {
                words::set_again(format!("bunny repo remove {name}"));
                commands::repo_remove(&name, &config, yes, &root)
            }
        },
        Command::Add {
            names,
            flatpak,
            config,
            yes,
            root,
        } => {
            if flatpak {
                words::set_again(format!("bunny add --flatpak {}", names.join(" ")));
                add_flatpak_cmd(&names, &config, yes, &root)
            } else {
                words::set_again(format!("bunny add {}", names.join(" ")));
                add_cmd(&names, &config, yes, &root)
            }
        }
        Command::Remove {
            names,
            config,
            yes,
            root,
        } => {
            words::set_again(format!("bunny remove {}", names.join(" ")));
            remove_cmd(&names, &config, yes, &root)
        }
        Command::Update {
            config,
            yes,
            sync,
            root,
        } => {
            words::set_again("bunny update".into());
            update_cmd(&config, yes, sync, &root)
        }
        Command::Install {
            disk,
            no_encrypt,
            efi_size,
            swap,
            no_zram,
            hibernate,
            home_disk,
            ssh,
            edit,
            config,
            dry_run,
            recommended,
            user,
            hostname,
            timezone,
            keymap,
            licenses,
            compile_all,
            loader,
            new_config,
            editor,
            password_stdin,
            yes,
            list_disks,
            lsblk,
            mounted,
            findmnt,
        } => commands::install_cmd(commands::InstallArgs {
            disk,
            no_encrypt,
            efi_size,
            swap,
            no_zram,
            hibernate,
            home_disk,
            ssh,
            edit,
            config,
            dry_run,
            recommended,
            user,
            hostname,
            timezone,
            keymap,
            licenses,
            compile_all,
            loader,
            new_config,
            editor,
            password_stdin,
            yes,
            list_disks,
            lsblk,
            mounted,
            findmnt,
        }),
        Command::Import {
            output,
            force,
            root,
        } => {
            let imported = import::from_system(&root)?;
            let text = imported.render();
            match output {
                Some(path) => {
                    if let Some(folder) = import::save(&path, &text, force)? {
                        eprintln!("✓ Created {}.", folder.display());
                    }
                    eprintln!("✓ Saved to {}.", path.display());
                    eprintln!("{}", imported.summary());
                    eprintln!("{}", crate::progress::say(&format!(
                        "Next: review it, then run `bunny plan {}`. It should say nothing needs to change.",
                        path.display()
                    )));
                }
                None => {
                    print!("{text}");
                    eprintln!("\n{}", imported.summary());
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Completions { shell } => {
            completions::write(shell, Cli::command(), &mut std::io::stdout())?;
            // Someone who typed it to see what it does gets told how to use
            // it. A shell's start-up file reads it through a pipe and sees
            // only the script.
            if std::io::IsTerminal::is_terminal(&std::io::stdout()) {
                eprintln!("\n{}", shell.how_to_turn_on());
            }
            Ok(ExitCode::SUCCESS)
        }
        // Silent when no name goes there: the shell then completes it itself.
        Command::TabNames { words } => Ok(match tab_names::offers(&words) {
            Some(offers) => {
                print!("{}", tab_names::render(&offers));
                ExitCode::SUCCESS
            }
            None => ExitCode::FAILURE,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// bunny's real command list: every command completes, and the options
    /// bunny passes to itself (`--in-session`, `--elevated`) don't.
    #[test]
    fn completions_cover_bunny_s_own_commands() {
        let mut out = Vec::new();
        completions::write(completions::Shell::Bash, Cli::command(), &mut out).unwrap();
        let script = String::from_utf8(out).unwrap();
        for word in [
            "status",
            "generations",
            "rollback",
            "completions",
            "--config",
        ] {
            assert!(script.contains(word), "missing {word}");
        }
        assert!(!script.contains("in-session"));
        assert!(!script.contains("elevated"));
        // Asked by the script, never offered: only its own call has it.
        assert_eq!(script.matches("tab-names").count(), 1);
    }
}
