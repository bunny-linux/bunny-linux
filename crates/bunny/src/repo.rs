//! What's available to install: the package repositories in `/var/db/repos`.
//!
//! Descriptions come from each repository's metadata cache
//! (`metadata/md5-cache`), which rsync and webrsync syncs include. Without it,
//! bunny still knows package names from the folder layout.

use std::collections::BTreeMap;
use std::path::Path;

use crate::import::strip_version;

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    /// `category/name`
    pub name: String,
    pub description: Option<String>,
}

impl Package {
    pub fn short(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
}

/// Every package in every repository, sorted by name.
pub fn all(root: &Path) -> Vec<Package> {
    let mut found: BTreeMap<String, Option<String>> = BTreeMap::new();
    let Ok(repos) = std::fs::read_dir(root.join("var/db/repos")) else {
        return Vec::new();
    };
    for repo in repos.flatten() {
        let repo = repo.path();
        if repo.join("metadata/md5-cache").is_dir() {
            from_cache(&repo.join("metadata/md5-cache"), &mut found);
        }
        // The folders too: a repository's cache can be missing or behind its
        // packages (a newly downloaded GURU didn't know nwg-displays until
        // the second try), and a package that's there is there.
        from_layout(&repo, &mut found);
    }
    found
        .into_iter()
        .map(|(name, description)| Package { name, description })
        .collect()
}

/// The same packages without their descriptions: only the folders are read,
/// not a file per version, so it's quick enough for Tab.
pub fn names(root: &Path) -> Vec<Package> {
    let mut found = BTreeMap::new();
    for repo in std::fs::read_dir(root.join("var/db/repos"))
        .into_iter()
        .flatten()
        .flatten()
    {
        from_layout(&repo.path(), &mut found);
    }
    found
        .into_iter()
        .map(|(name, description)| Package { name, description })
        .collect()
}

/// `metadata/md5-cache/<category>/<name>-<version>` files have a
/// `DESCRIPTION=` line.
fn from_cache(cache: &Path, found: &mut BTreeMap<String, Option<String>>) {
    for category in std::fs::read_dir(cache).into_iter().flatten().flatten() {
        let cat = category.file_name().to_string_lossy().into_owned();
        for entry in std::fs::read_dir(category.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let pf = entry.file_name().to_string_lossy().into_owned();
            let full = format!("{cat}/{pf}");
            let Some(name) = strip_version(&full) else {
                continue;
            };
            let slot = found.entry(name.to_string()).or_default();
            if slot.is_none() {
                *slot = std::fs::read_to_string(entry.path()).ok().and_then(|text| {
                    text.lines()
                        .find_map(|l| l.strip_prefix("DESCRIPTION="))
                        .map(|d| d.trim().to_string())
                });
            }
        }
    }
}

/// The `<category>/<name>/` folders (categories contain a dash or are
/// `virtual`). Packages already found keep their description.
fn from_layout(repo: &Path, found: &mut BTreeMap<String, Option<String>>) {
    for category in std::fs::read_dir(repo).into_iter().flatten().flatten() {
        let cat = category.file_name().to_string_lossy().into_owned();
        if !(cat.contains('-') || cat == "virtual") || !category.path().is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(category.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            if entry.path().is_dir() {
                let name = format!("{cat}/{}", entry.file_name().to_string_lossy());
                found.entry(name).or_default();
            }
        }
    }
}

/// Packages matching `query`, best matches first: exact name, name starts
/// with, name contains, then description contains.
pub fn search(packages: &[Package], query: &str) -> Vec<Package> {
    let q = query.to_lowercase();
    let mut scored: Vec<(u8, &Package)> = packages
        .iter()
        .filter_map(|p| {
            let short = p.short().to_lowercase();
            let score = if short == q || p.name.to_lowercase() == q {
                0
            } else if short.starts_with(&q) {
                1
            } else if p.name.to_lowercase().contains(&q) {
                2
            } else if p
                .description
                .as_ref()
                .is_some_and(|d| d.to_lowercase().contains(&q))
            {
                3
            } else {
                return None;
            };
            Some((score, p))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, p)| p.clone()).collect()
}

#[derive(Debug, PartialEq)]
pub enum Resolved {
    Found(String),
    /// Several packages have that name in different categories.
    Ambiguous(Vec<String>),
    /// Nothing by that name; similar names, if any.
    NotFound(Vec<String>),
}

/// Turns what the user typed (`firefox` or `www-client/firefox`) into a full name.
pub fn resolve(packages: &[Package], input: &str) -> Resolved {
    let input = input.trim();
    if input.contains('/') {
        let plain = input.split(':').next().unwrap_or(input);
        return if packages.iter().any(|p| p.name == plain) {
            Resolved::Found(input.to_string())
        } else {
            Resolved::NotFound(similar(packages, plain.rsplit('/').next().unwrap_or(plain)))
        };
    }
    let mut matches: Vec<String> = packages
        .iter()
        .filter(|p| p.short() == input)
        .map(|p| p.name.clone())
        .collect();
    // `git` means dev-vcs/git, not the system account packages Gentoo also
    // calls git (acct-group/git, acct-user/git), and `openssh` means
    // net-misc/openssh, not virtual/openssh: those only count when nothing
    // else has the name.
    let real: Vec<String> = matches
        .iter()
        .filter(|n| !is_helper_package(n))
        .cloned()
        .collect();
    if !real.is_empty() {
        matches = real;
    }
    match matches.len() {
        0 => Resolved::NotFound(similar(packages, input)),
        1 => Resolved::Found(matches[0].clone()),
        _ => Resolved::Ambiguous(matches),
    }
}

/// The 3 closest names: the same name in any category first (`app-misc/tree`
/// → `app-text/tree`), then typos one or two keys away (`mvp` → `mpv`,
/// `firefx` → `firefox`), then names that start with, or contain, what was
/// typed.
pub fn similar(packages: &[Package], name: &str) -> Vec<String> {
    let name = name.to_lowercase();
    let mut found: Vec<String> = packages
        .iter()
        .filter(|p| p.short().to_lowercase() == name)
        .map(|p| p.name.clone())
        .collect();
    found.sort();
    // Typos: one key away for short names, two for longer ones, closest
    // first. Very short names would match too much.
    let most = if name.chars().count() >= 6 { 2 } else { 1 };
    if name.chars().count() >= 3 {
        let mut typos: Vec<((usize, usize, bool), String)> = packages
            .iter()
            .filter_map(|p| {
                let short = p.short().to_lowercase();
                let d = typo_distance(&name, &short, most)?;
                // Same letters in another order (`mvp`/`mpv`) is the
                // likeliest typo, so it comes first among equals.
                let mut x: Vec<char> = name.chars().collect();
                let mut y: Vec<char> = short.chars().collect();
                x.sort_unstable();
                y.sort_unstable();
                let anagram = usize::from(x != y);
                (d > 0).then(|| ((d, anagram, is_helper_package(&p.name)), p.name.clone()))
            })
            .filter(|(_, n)| !found.contains(n))
            .collect();
        typos.sort();
        typos.dedup();
        found.extend(typos.into_iter().map(|(_, n)| n));
    }
    let stem: String = name.chars().take(name.chars().count().max(4) - 1).collect();
    for p in search(packages, &stem) {
        if p.short().contains(&stem) && !found.contains(&p.name) {
            found.push(p.name);
        }
    }
    found.truncate(3);
    found
}

/// Packages that exist for other packages' sake: system accounts and
/// virtuals. Nobody types `git` meaning acct-user/git.
pub fn is_helper_package(name: &str) -> bool {
    name.starts_with("acct-group/")
        || name.starts_with("acct-user/")
        || name.starts_with("virtual/")
}

/// How many keys apart two names are: a letter added, dropped, changed, or
/// two neighbours swapped (`mvp`/`mpv`), counting each as one. `None` when
/// it's more than `most`.
fn typo_distance(a: &str, b: &str, most: usize) -> Option<usize> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    (d[n][m] <= most).then_some(d[n][m])
}

/// Suggestions for a name that matched nothing: the same "Did you mean" as
/// `bunny add`, for a single word or a full `category/name`.
pub fn suggest(packages: &[Package], query: &str) -> Vec<String> {
    let query = query.trim();
    if query.is_empty() || query.contains(char::is_whitespace) {
        return Vec::new();
    }
    let name = query.split(':').next().unwrap_or(query);
    similar(packages, name.rsplit('/').next().unwrap_or(name))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn fake_repos() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("var/db/repos/gentoo/metadata/md5-cache");
        for (pf, desc) in [
            ("app-misc/tmux-3.6a", "Terminal multiplexer"),
            ("app-misc/tmux-3.5", "Terminal multiplexer"),
            ("www-client/firefox-133.0", "Firefox Web Browser"),
            (
                "www-client/firefox-bin-133.0",
                "Firefox Web Browser (binary)",
            ),
            (
                "app-editors/neovim-0.11.0",
                "Vim-fork focused on extensibility and agility",
            ),
            (
                "dev-python/pip-25.0",
                "The PyPA recommended tool for installing Python packages",
            ),
            ("app-admin/pip-1.0", "Something else called pip"),
            ("app-text/tree-2.2.1", "Lists directories recursively"),
            ("dev-libs/tre-0.9.0", "Lightweight regex library"),
            ("app-emacs/treepy-0.1.2", "Generic tree traversal for Emacs"),
            (
                "app-emacs/treemacs-3.1",
                "A tree layout file explorer for Emacs",
            ),
        ] {
            let path = cache.join(pf);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(
                path,
                format!("DEFINED_PHASES=install\nDEPEND=dev-libs/libevent\nDESCRIPTION={desc}\nEAPI=8\nHOMEPAGE=https://example.org\n"),
            )
            .unwrap();
        }
        // An overlay without a cache: names from folders.
        let guru = dir.path().join("var/db/repos/guru");
        std::fs::create_dir_all(guru.join("gui-apps/quickshell")).unwrap();
        std::fs::create_dir_all(guru.join("metadata")).unwrap();
        dir
    }

    #[test]
    fn reads_all_packages() {
        let root = fake_repos();
        let all = all(root.path());
        let names: Vec<_> = all.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "app-admin/pip",
                "app-editors/neovim",
                "app-emacs/treemacs",
                "app-emacs/treepy",
                "app-misc/tmux",
                "app-text/tree",
                "dev-libs/tre",
                "dev-python/pip",
                "gui-apps/quickshell",
                "www-client/firefox",
                "www-client/firefox-bin"
            ]
        );
        assert_eq!(all[4].description.as_deref(), Some("Terminal multiplexer"));
        assert_eq!(all[8].description, None);
    }

    #[test]
    fn helper_packages_dont_make_a_name_ambiguous() {
        let p = |n: &str| Package {
            name: n.into(),
            description: None,
        };
        let all = vec![
            p("acct-group/git"),
            p("acct-user/git"),
            p("dev-vcs/git"),
            p("virtual/openssh"),
            p("net-misc/openssh"),
            p("app-misc/jq"),
            p("dev-python/jq"),
            p("acct-user/tor"),
        ];
        assert!(matches!(resolve(&all, "git"), Resolved::Found(n) if n == "dev-vcs/git"));
        assert!(matches!(resolve(&all, "openssh"), Resolved::Found(n) if n == "net-misc/openssh"));
        assert!(matches!(resolve(&all, "jq"), Resolved::Ambiguous(v) if v.len() == 2));
        // Only a helper has the name: still found.
        assert!(matches!(resolve(&all, "tor"), Resolved::Found(n) if n == "acct-user/tor"));
    }

    #[test]
    fn typos_are_suggested() {
        let all = all(fake_repos().path());
        // tmux: one key dropped, two swapped.
        assert_eq!(
            similar(&all, "tmx").first().map(String::as_str),
            Some("app-misc/tmux")
        );
        assert_eq!(
            similar(&all, "tumx").first().map(String::as_str),
            Some("app-misc/tmux")
        );
        // firefox: one key dropped, at the front.
        assert_eq!(
            similar(&all, "firefx").first().map(String::as_str),
            Some("www-client/firefox")
        );
        assert_eq!(typo_distance("mvp", "mpv", 1), Some(1));
        assert_eq!(typo_distance("neovim", "neovm", 2), Some(1));
        assert_eq!(typo_distance("abc", "xyz", 1), None);
    }

    #[test]
    fn searches_best_first() {
        let all = all(fake_repos().path());
        let names = |q| {
            search(&all, q)
                .into_iter()
                .map(|p| p.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names("firefox"),
            ["www-client/firefox", "www-client/firefox-bin"]
        );
        assert_eq!(
            names("browser"),
            ["www-client/firefox", "www-client/firefox-bin"]
        );
        assert_eq!(names("multiplexer"), ["app-misc/tmux"]);
        assert!(names("nothing-like-this").is_empty());
    }

    #[test]
    fn resolves_names() {
        let all = all(fake_repos().path());
        assert_eq!(
            resolve(&all, "tmux"),
            Resolved::Found("app-misc/tmux".into())
        );
        assert_eq!(
            resolve(&all, "www-client/firefox"),
            Resolved::Found("www-client/firefox".into())
        );
        assert_eq!(
            resolve(&all, "pip"),
            Resolved::Ambiguous(vec!["app-admin/pip".into(), "dev-python/pip".into()])
        );
        assert_eq!(
            resolve(&all, "tmuxx"),
            Resolved::NotFound(vec!["app-misc/tmux".into()])
        );
        assert_eq!(
            resolve(&all, "app-misc/tmuxx"),
            Resolved::NotFound(vec!["app-misc/tmux".into()])
        );
        // From the Friday test: the same name in another category first.
        match resolve(&all, "app-misc/tree") {
            Resolved::NotFound(names) => {
                assert_eq!(names[0], "app-text/tree", "{names:?}");
                assert_eq!(names.len(), 3, "{names:?}");
            }
            other => panic!("{other:?}"),
        }
    }
}
