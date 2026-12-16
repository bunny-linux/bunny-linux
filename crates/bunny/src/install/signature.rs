//! Checking that the stage3 really comes from Gentoo: its detached OpenPGP
//! signature (`<stage3>.tar.xz.asc`), checked with Gentoo's release key
//! from the live system (`sec-keys/openpgp-keys-gentoo-release`), never
//! with a key from the mirror.
//!
//! The SHA512 checksum alone can't do this: it comes from the same mirror
//! as the download, so a mirror that changed the stage3 could change its
//! checksum too. The signature can only be made with Gentoo's private key.
//!
//! `gpgv` does the check. It's GnuPG's small verify-only tool: it reads a
//! keyring file and the signature, starts no background programs, and
//! writes nothing. The key ships armored (`.asc`); gpgv wants the plain
//! binary form, which [`dearmor`] makes.

use std::path::{Path, PathBuf};

/// Gentoo's release keys on the live system (and on every Gentoo system:
/// Portage's own sync check needs them).
pub const GENTOO_KEY: &str = "/usr/share/openpgp-keys/gentoo-release.asc";

/// Another file of Gentoo's keys, for a live system that keeps them
/// elsewhere (and for the VM test of a refused signature). Only someone
/// who already runs bunny install as root can set it.
pub const KEY_VARIABLE: &str = "BUNNY_GENTOO_KEY";

/// The keys the stage3's signature is checked with: [`KEY_VARIABLE`] if
/// set, otherwise [`GENTOO_KEY`].
pub fn key_path() -> PathBuf {
    std::env::var_os(KEY_VARIABLE)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(GENTOO_KEY))
}

/// A fingerprint the way Gentoo's signatures page writes it: groups of
/// four, with a wider gap in the middle.
pub fn spaced(fingerprint: &str) -> String {
    let groups: Vec<&str> = fingerprint
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    if groups.len() == 10 {
        format!("{}  {}", groups[..5].join(" "), groups[5..].join(" "))
    } else {
        groups.join(" ")
    }
}

/// What to do when the check can't run, said before any disk is touched.
const HOW_TO_GET_THEM: &str =
    "On the Bunny Linux USB both are there. From another Gentoo live system:\n    \
     emerge --ask --oneshot app-crypt/gnupg sec-keys/openpgp-keys-gentoo-release\n  \
     then start the install again.";

/// Why the signature can't be checked on this computer (no `gpgv` in
/// `path`, or no Gentoo key at `key`), in plain words; `None` if it can.
/// `bunny install` asks this before any question or disk.
pub fn missing(key: &Path, path: Option<&std::ffi::OsStr>) -> Option<String> {
    let has_gpgv = path
        .map(|p| std::env::split_paths(p).any(|dir| dir.join("gpgv").is_file()))
        .unwrap_or(false);
    let has_key = key.is_file();
    let what = match (has_gpgv, has_key) {
        (true, true) => return None,
        (false, true) => "gpgv (GnuPG's signature checker, from app-crypt/gnupg)".to_string(),
        (true, false) => format!(
            "Gentoo's release key ({}, from sec-keys/openpgp-keys-gentoo-release)",
            key.display()
        ),
        (false, false) => format!(
            "gpgv (from app-crypt/gnupg) and Gentoo's release key ({}, from\n  \
             sec-keys/openpgp-keys-gentoo-release)",
            key.display()
        ),
    };
    Some(format!(
        "bunny install checks Gentoo's signature on the base system it downloads,\n  \
         but this computer doesn't have {what}.\n  \
         Nothing was changed.\n  {HOW_TO_GET_THEM}"
    ))
}

/// The binary form of an ASCII-armored OpenPGP file: every
/// `-----BEGIN PGP …-----` block, its base64 decoded, one after another
/// (a binary keyring is just its keys' packets in a row). `None` if the
/// file has no block, or a block isn't valid base64.
pub fn dearmor(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut blocks = 0;
    let mut lines = text.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if !(line.starts_with("-----BEGIN PGP ") && line.ends_with("-----")) {
            continue;
        }
        // Header lines ("Comment: …") end at the first empty line.
        let mut in_headers = true;
        let mut body = String::new();
        let mut ended = false;
        for line in lines.by_ref() {
            if line.starts_with("-----END PGP ") {
                ended = true;
                break;
            }
            if in_headers {
                if line.is_empty() {
                    in_headers = false;
                } else if !line.contains(": ") {
                    // No headers at all: this is already the body.
                    in_headers = false;
                    body.push_str(line);
                }
                continue;
            }
            // The checksum line (`=abcd`) after the body isn't key data.
            if line.starts_with('=') {
                continue;
            }
            body.push_str(line);
        }
        if !ended {
            return None;
        }
        out.extend(base64(&body)?);
        blocks += 1;
    }
    (blocks > 0 && !out.is_empty()).then_some(out)
}

/// Standard base64 (RFC 4648, with `=` padding), as armor uses.
fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let chunks = bytes.len() / 4;
    for (i, chunk) in bytes.chunks(4).enumerate() {
        let pad = chunk.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && i + 1 != chunks) {
            return None;
        }
        let mut n = 0u32;
        for &b in &chunk[..4 - pad] {
            n = (n << 6) | value(b)?;
        }
        n <<= 6 * pad as u32;
        let three = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&three[..3 - pad]);
    }
    Some(out)
}

/// What gpgv said about a signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Made by a key in Gentoo's release keyring, and the file is
    /// unchanged. The key's full fingerprint, for the install log.
    Good { fingerprint: String },
    /// Anything else, in plain words: why the file can't be trusted.
    Refused(String),
}

/// Reads gpgv's machine-readable lines (`--status-fd 1`, each starting
/// `[GNUPG:] `). Only a `GOODSIG` together with a `VALIDSIG`, and none of
/// the warnings, is good: anything unexpected refuses (fail closed).
pub fn verdict(status: &str) -> Verdict {
    let mut good = false;
    let mut fingerprint = None;
    let mut problem: Option<&str> = None;
    for line in status.lines() {
        let Some(rest) = line.trim().strip_prefix("[GNUPG:] ") else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let keyword = words.next().unwrap_or("");
        let words: Vec<&str> = words.collect();
        let refuse = |p: &mut Option<&str>, why: &'static str| {
            p.get_or_insert(why);
        };
        match keyword {
            "GOODSIG" => good = true,
            // VALIDSIG <fpr> <date> <ts> <expires> <version> <reserved>
            // <pubkey algo> <hash algo> <class> <primary key fpr>
            "VALIDSIG" => {
                fingerprint = words.get(9).or(words.first()).map(|f| f.to_string());
            }
            "BADSIG" => refuse(
                &mut problem,
                "The download doesn't match Gentoo's signature: it was changed or damaged\n  \
                 after Gentoo signed it.",
            ),
            "EXPKEYSIG" => refuse(
                &mut problem,
                "It's signed with a Gentoo key that this computer's copy says has expired.\n  \
                 Your copy of Gentoo's keys is probably old: update\n  \
                 sec-keys/openpgp-keys-gentoo-release (or use a newer Bunny Linux USB).",
            ),
            "REVKEYSIG" => refuse(
                &mut problem,
                "It's signed with a Gentoo key that has been revoked (withdrawn), so it\n  \
                 can't be trusted.",
            ),
            "EXPSIG" => refuse(&mut problem, "Its signature has expired."),
            // ERRSIG … <rc>: 9 is "no public key", i.e. not a key in
            // Gentoo's release keyring.
            "ERRSIG" if words.get(5) == Some(&"9") => refuse(
                &mut problem,
                "It's signed, but not with any of Gentoo's release keys.",
            ),
            "ERRSIG" => refuse(&mut problem, "Its signature couldn't be read."),
            "NO_PUBKEY" => refuse(
                &mut problem,
                "It's signed, but not with any of Gentoo's release keys.",
            ),
            "NODATA" => refuse(&mut problem, "The signature file holds no signature."),
            _ => {}
        }
    }
    if let Some(why) = problem {
        return Verdict::Refused(why.to_string());
    }
    match (good, fingerprint) {
        (true, Some(fingerprint)) => Verdict::Good { fingerprint },
        _ => Verdict::Refused("The signature couldn't be checked (gpgv gave no answer).".into()),
    }
}

/// The message for a refused stage3, with what to do.
pub fn refused_message(file: &str, why: &str) -> String {
    format!(
        "bunny install stopped: the base system it downloaded ({file}) didn't pass\n  \
         Gentoo's signature check, so it wasn't used.\n  \
         {why}\n  \
         Run bunny install again: it downloads a fresh copy. If this keeps happening,\n  \
         the mirror may be serving a bad file; nothing from it was unpacked."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Armor of the bytes 0..=255, made with `gpg --enarmor`-style
    /// formatting (64-character lines, a header, a checksum line).
    fn armored(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut b64 = String::new();
        for chunk in bytes.chunks(3) {
            let n = (chunk[0] as u32) << 16
                | (*chunk.get(1).unwrap_or(&0) as u32) << 8
                | *chunk.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= chunk.len() {
                    b64.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    b64.push('=');
                }
            }
        }
        let body: Vec<String> = b64
            .as_bytes()
            .chunks(64)
            .map(|c| String::from_utf8(c.to_vec()).unwrap())
            .collect();
        format!(
            "-----BEGIN PGP PUBLIC KEY BLOCK-----\nComment: a test key\n\n{}\n=AbCd\n-----END PGP PUBLIC KEY BLOCK-----\n",
            body.join("\n")
        )
    }

    #[test]
    fn dearmors_a_key_and_several_blocks() {
        let one: Vec<u8> = (0..=255).collect();
        assert_eq!(dearmor(&armored(&one)), Some(one.clone()));
        // Two keys in one file, with text around them: both, in order.
        let two = vec![1u8, 2, 3, 4];
        let both = format!("Gentoo keys\n{}\n{}", armored(&one), armored(&two));
        let mut want = one.clone();
        want.extend(&two);
        assert_eq!(dearmor(&both), Some(want));
        // Every padding length.
        for len in 1..=6 {
            let bytes: Vec<u8> = (0..len).map(|i| i * 37).collect();
            assert_eq!(dearmor(&armored(&bytes)), Some(bytes));
        }
    }

    #[test]
    fn refuses_what_isnt_a_key() {
        assert_eq!(dearmor(""), None);
        assert_eq!(dearmor("just some text\n"), None);
        // Cut off before its end line.
        let cut = armored(&[1, 2, 3]).replace("-----END PGP PUBLIC KEY BLOCK-----\n", "");
        assert_eq!(dearmor(&cut), None);
        // Not base64.
        let bad =
            "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nab$d\n-----END PGP PUBLIC KEY BLOCK-----\n";
        assert_eq!(dearmor(bad), None);
    }

    const VALID: &str = "[GNUPG:] VALIDSIG 534E4209AB49EEE1C19D96162C44695DB9F6043D 2026-12-13 1797120000 0 4 0 1 10 00 13EBBDBEDE7A12775DFDB1BABB572E0E2D182910";

    #[test]
    fn a_good_signature_names_the_primary_key() {
        let status = format!(
            "[GNUPG:] NEWSIG\n[GNUPG:] KEY_CONSIDERED 13EB 0\n[GNUPG:] SIG_ID x 2026-12-13 1797120000\n\
             [GNUPG:] GOODSIG 2C44695DB9F6043D Gentoo Linux Release Engineering (Automated Weekly Release Key) <releng@gentoo.org>\n\
             {VALID}\ngpgv: Good signature\n"
        );
        assert_eq!(
            verdict(&status),
            Verdict::Good {
                fingerprint: "13EBBDBEDE7A12775DFDB1BABB572E0E2D182910".into()
            }
        );
    }

    #[test]
    fn everything_else_is_refused() {
        let refused = |status: &str, says: &str| match verdict(status) {
            Verdict::Refused(why) => assert!(why.contains(says), "{status}: {why}"),
            good => panic!("{status} was accepted: {good:?}"),
        };
        refused(
            "[GNUPG:] BADSIG 2C44695DB9F6043D Gentoo\n",
            "changed or damaged",
        );
        refused(
            "[GNUPG:] ERRSIG 1111222233334444 1 10 00 1797120000 9 -\n[GNUPG:] NO_PUBKEY 1111222233334444\n",
            "not with any of Gentoo's release keys",
        );
        refused(
            "[GNUPG:] ERRSIG 1111222233334444 1 10 00 1797120000 4 -\n",
            "couldn't be read",
        );
        refused(
            &format!("[GNUPG:] EXPKEYSIG 2C44 Gentoo\n{VALID}\n"),
            "expired",
        );
        refused(
            &format!("[GNUPG:] REVKEYSIG 2C44 Gentoo\n{VALID}\n"),
            "revoked",
        );
        refused("[GNUPG:] NODATA 1\n", "no signature");
        // No answer at all (gpgv missing, crashed or printed nothing).
        refused("", "couldn't be checked");
        refused("gpgv: can't open signed data\n", "couldn't be checked");
        // A GOODSIG without VALIDSIG isn't enough, nor the other way round.
        refused("[GNUPG:] GOODSIG 2C44 Gentoo\n", "couldn't be checked");
        refused(VALID, "couldn't be checked");
        // A bad signature anywhere wins over a good one.
        refused(
            &format!("[GNUPG:] GOODSIG 2C44 Gentoo\n{VALID}\n[GNUPG:] BADSIG 2C44 Gentoo\n"),
            "changed or damaged",
        );
    }

    #[test]
    fn fingerprints_are_spaced_like_gentoo_writes_them() {
        assert_eq!(
            spaced("13EBBDBEDE7A12775DFDB1BABB572E0E2D182910"),
            "13EB BDBE DE7A 1277 5DFD  B1BA BB57 2E0E 2D18 2910"
        );
        assert_eq!(spaced("ABCD1234"), "ABCD 1234");
    }

    #[test]
    fn says_what_is_missing_before_any_disk() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let key = dir.path().join("gentoo-release.asc");
        let path = std::ffi::OsString::from(bin.as_os_str());

        let both = missing(&key, Some(&path)).unwrap();
        assert!(
            both.contains("gpgv (from app-crypt/gnupg) and Gentoo's release key"),
            "{both}"
        );
        assert!(both.contains("Nothing was changed."));
        assert!(both.contains("emerge --ask --oneshot app-crypt/gnupg"));
        assert!(missing(&key, None).is_some());

        std::fs::write(&key, "key").unwrap();
        let no_gpgv = missing(&key, Some(&path)).unwrap();
        assert!(no_gpgv.contains("doesn't have gpgv (GnuPG's"), "{no_gpgv}");

        std::fs::write(bin.join("gpgv"), "").unwrap();
        assert_eq!(missing(&key, Some(&path)), None);

        std::fs::remove_file(&key).unwrap();
        let no_key = missing(&key, Some(&path)).unwrap();
        assert!(
            no_key.contains("doesn't have Gentoo's release key"),
            "{no_key}"
        );
    }
}
