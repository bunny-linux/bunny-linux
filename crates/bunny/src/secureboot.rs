//! Secure Boot: what the firmware says, and the pieces bunny uses to turn
//! it on (docs/DESIGN.md, "Secure Boot and gaming").
//!
//! With `[boot] secure_boot = true` a switch installs sbctl, makes your own
//! keys (`sbctl create-keys`, kept in /var/lib/sbctl, root only), turns on
//! Gentoo's `secureboot` USE flag (distribution kernels sign themselves with
//! sbctl's key) and sets GRUB up to start with them (grub-install
//! `--disable-shim-lock` with its modules built in, then `sbctl sign -s`).
//! `bunny secure-boot enroll` puts the keys into the firmware. GRUB only for
//! now: with Limine, `bunny boot-menu` writes the hashes of what the menu
//! starts and locks the menu into Limine (`boot/limine_hashes.rs`,
//! `boot/limine_lock.rs`), but a switch doesn't take the setting yet.

use std::path::Path;

/// The EFI global variables' GUID (SecureBoot, SetupMode).
const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
/// The firmware's signature databases' GUID (`db`: who may start).
const IMAGE_SECURITY: &str = "d719b2cb-3d3a-4596-a3bc-dad00e67656f";
/// A copy of your db *certificate* (public, no key) that anyone can read,
/// so `bunny status` as your user can check the firmware has it. bunny
/// writes it when it makes the keys, and on any switch that finds it
/// missing.
pub const PUBLIC_CERT: &str = "var/lib/bunny/secure-boot/db.pem";

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Started in legacy BIOS mode: there's no Secure Boot.
    Legacy,
    Uefi {
        /// `None` when the firmware doesn't have the variable (no Secure
        /// Boot support) or it can't be read.
        on: Option<bool>,
        /// Setup Mode: the firmware has no platform key, so your own keys
        /// can be enrolled.
        setup_mode: Option<bool>,
        /// Your certificate is in the firmware's `db`: `None` when that
        /// can't be checked (no certificate to compare, or the firmware's
        /// list can't be read).
        own_keys: Option<bool>,
    },
}

/// A one-byte EFI variable (after the 4 attribute bytes): 1 is on.
fn flag(root: &Path, name: &str) -> Option<bool> {
    let bytes = std::fs::read(
        root.join("sys/firmware/efi/efivars")
            .join(format!("{name}-{GLOBAL}")),
    )
    .ok()?;
    bytes.get(4).map(|b| *b == 1)
}

pub fn read(root: &Path) -> State {
    if !root.join("sys/firmware/efi").is_dir() {
        return State::Legacy;
    }
    State::Uefi {
        on: flag(root, "SecureBoot"),
        setup_mode: flag(root, "SetupMode"),
        own_keys: own_keys(
            your_certificate(root),
            std::fs::read(
                root.join("sys/firmware/efi/efivars")
                    .join(format!("db-{IMAGE_SECURITY}")),
            )
            .ok(),
            root.join(DB_KEY).try_exists(),
        ),
    }
}

/// Whether the firmware's `db` holds your certificate: checked against
/// what the firmware itself trusts, not only "sbctl made keys" (which
/// says nothing about the firmware, and which only root can see).
/// `None` when it can't be told: then `bunny status` says so instead of
/// guessing.
fn own_keys(
    cert: Option<Vec<u8>>,
    db: Option<Vec<u8>>,
    key: std::io::Result<bool>,
) -> Option<bool> {
    match (cert, db) {
        (Some(cert), Some(db)) => Some(contains(&db, &cert)),
        // No keys made on this system at all: they can't be yours.
        (None, _) if matches!(key, Ok(false)) => Some(false),
        _ => None,
    }
}

/// Your certificate, from sbctl's folder (root only) or bunny's public copy.
pub fn your_certificate(root: &Path) -> Option<Vec<u8>> {
    own_certificate(root).or_else(|| public_certificate(root))
}

/// bunny's public copy of your certificate (see [`PUBLIC_CERT`]).
fn public_certificate(root: &Path) -> Option<Vec<u8>> {
    let pem = std::fs::read_to_string(root.join(PUBLIC_CERT)).ok()?;
    let der = pem_to_der(&pem)?;
    signer_id(&der)?;
    Some(der)
}

impl State {
    /// `bunny status`'s line: mark, text, and what to know (if anything).
    /// With Limine the advice differs: bunny refuses `secure_boot = true`
    /// there, and the firmware checks only Limine itself.
    pub fn status_line(&self, limine: bool) -> (&'static str, String, Option<&'static str>) {
        let turn_it_on = if limine {
            "This computer starts with Limine, and bunny can only turn Secure Boot on with \
             GRUB so far. The Guide's \"Secure Boot\" page says what works today."
        } else {
            "To turn it on: `secure_boot = true` under [boot] in the host file, `bunny apply`, \
             then `bunny secure-boot enroll` (the Guide's \"Secure Boot\" page)."
        };
        match self {
            State::Legacy => (
                "·",
                "not available: this computer started in legacy BIOS mode".into(),
                None,
            ),
            State::Uefi { on: None, .. } => (
                "·",
                "the firmware doesn't say (no Secure Boot support, or it can't be read)".into(),
                None,
            ),
            State::Uefi {
                on: Some(true),
                own_keys,
                ..
            } => (
                "✓",
                match own_keys {
                    Some(true) => "on, with your own keys (sbctl)".into(),
                    _ => "on".into(),
                },
                match own_keys {
                    None => Some(
                        "Whose keys the firmware has can't be checked from here: run `bunny \
                         status` as root to see.",
                    ),
                    Some(_) if limine => Some(
                        "The firmware checks only Limine itself. Nothing checks its menu or \
                         the kernels yet.",
                    ),
                    _ => None,
                },
            ),
            State::Uefi {
                on: Some(false),
                setup_mode: Some(true),
                ..
            } => (
                "·",
                "off; the firmware is in Setup Mode, ready for your own keys".into(),
                Some(turn_it_on),
            ),
            State::Uefi {
                on: Some(false), ..
            } => ("·", "off".into(), Some(turn_it_on)),
        }
    }
}

/// The package that makes and enrolls the keys and signs boot files.
pub const SBCTL: &str = "app-crypt/sbctl";

/// Where sbctl keeps the key that signs boot files.
pub const DB_KEY: &str = "var/lib/sbctl/keys/db/db.key";

/// Whether sbctl has made keys on the system at `root`.
pub fn has_keys(root: &Path) -> bool {
    root.join(DB_KEY).exists()
}

/// Whether sbctl is installed.
pub fn has_sbctl(root: &Path) -> bool {
    ["usr/bin/sbctl", "usr/sbin/sbctl", "usr/local/bin/sbctl"]
        .iter()
        .any(|p| root.join(p).is_file())
}

/// GRUB's modules, built into its boot file: with Secure Boot on, GRUB
/// won't load modules from the disk. What a Bunny Linux system needs to
/// start (btrfs on LUKS, the FAT EFI partition), plus the menu's own.
pub const GRUB_MODULES: &[&str] = &[
    "all_video",
    "boot",
    "btrfs",
    "cat",
    "chain",
    "configfile",
    "cryptodisk",
    "echo",
    "efifwsetup",
    "efinet",
    "ext2",
    "fat",
    "font",
    "gcry_rijndael",
    "gcry_sha256",
    "gcry_sha512",
    "gettext",
    "gfxmenu",
    "gfxterm",
    "gfxterm_background",
    "gzio",
    "halt",
    "help",
    "keystatus",
    "loadenv",
    "linux",
    "ls",
    "luks2",
    "minicmd",
    "normal",
    "part_gpt",
    "part_msdos",
    "png",
    "probe",
    "reboot",
    "regexp",
    "search",
    "search_fs_file",
    "search_fs_uuid",
    "search_label",
    "sleep",
    "test",
    "tpm",
    "true",
    "video",
    "zstd",
];

/// Whether an EFI program (a PE file) carries a signature: its certificate
/// table isn't empty. Says nothing about whose signature it is: see
/// [`signed_by_you`].
pub fn is_signed(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| pe_has_signature(&bytes))
}

/// Where sbctl keeps the certificate that goes with [`DB_KEY`]: the one the
/// firmware checks signatures against once the keys are enrolled.
pub const DB_CERT: &str = "var/lib/sbctl/keys/db/db.pem";

/// Whether an EFI program is signed with *your* key (sbctl's, on the system
/// at `root`), not only signed. A kernel can arrive signed by someone else:
/// Gentoo's `secureboot.eclass` doesn't sign files from a ready-made
/// package, they keep the signature they were built with, and the firmware
/// refuses those once only your keys and Microsoft's are enrolled.
///
/// Checked the way the firmware finds the signer: a signature names its
/// signer by issuer and serial number (`IssuerAndSerialNumber`), and that
/// pair, as one piece, must be your certificate's. This is a check before
/// enrolling, so a file signed by someone else doesn't stop the computer
/// from starting; it doesn't check the signature's maths (the firmware
/// does). When your certificate can't be read, nothing counts as yours:
/// it fails closed, so enroll stops rather than guess.
pub fn signed_by_you(root: &Path, path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    match own_certificate(root) {
        Some(cert) => pe_signed_by(&bytes, &cert),
        None => false,
    }
}

/// The kernels in /boot that aren't signed with your key, for `bunny
/// status`: with Secure Boot on and your keys in the firmware, the
/// firmware won't start them. A kernel gets there unsigned when it's
/// installed by plain `emerge` (a ready-made kernel keeps the signature it
/// was built with) or when signing it failed.
///
/// `None` when it can't be told: no certificate to compare with, or /boot
/// (or a kernel in it) can't be read, as on an encrypted install when
/// you're not root. Then status says nothing rather than warn about
/// kernels it couldn't look at.
pub fn kernels_not_yours(root: &Path) -> Option<Vec<String>> {
    let cert = your_certificate(root)?;
    // `current_files` treats an unreadable /boot as empty: check first.
    std::fs::read_dir(root.join("boot")).ok()?;
    let mut not_yours = Vec::new();
    for name in crate::kernels::current_files(root) {
        if !name.starts_with("vmlinuz-") {
            continue;
        }
        let bytes = std::fs::read(root.join("boot").join(&name)).ok()?;
        if !pe_signed_by(&bytes, &cert) {
            not_yours.push(name);
        }
    }
    Some(not_yours)
}

/// Your db certificate (DER), from sbctl's PEM file.
pub fn own_certificate(root: &Path) -> Option<Vec<u8>> {
    let pem = std::fs::read_to_string(root.join(DB_CERT)).ok()?;
    let der = pem_to_der(&pem)?;
    signer_id(&der)?;
    Some(der)
}

/// The certificate table of a PE file: (file offset, size). Empty when
/// unsigned; `None` when it isn't a PE file.
fn certificate_table(bytes: &[u8]) -> Option<(usize, usize)> {
    let u16_at = |at: usize| -> Option<usize> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
    };
    let u32_at = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    if bytes.get(0..2)? != b"MZ" {
        return None;
    }
    let pe = u32_at(0x3c)?;
    if bytes.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let optional = pe + 24;
    // The data directories start after the optional header's fixed part: 96
    // bytes for PE32, 112 for PE32+. The certificate table is the fifth
    // (index 4), 8 bytes each; its "address" is a file offset.
    let directories = match u16_at(optional)? {
        0x10b => optional + 96,
        0x20b => optional + 112,
        _ => return None,
    };
    let entry = directories + 4 * 8;
    Some((u32_at(entry)?, u32_at(entry + 4)?))
}

fn pe_has_signature(bytes: &[u8]) -> bool {
    certificate_table(bytes).is_some_and(|(_, size)| size > 0)
}

/// Whether the PE file's signatures name `cert` (DER) as their signer.
pub fn pe_signed_by(bytes: &[u8], cert: &[u8]) -> bool {
    let Some((offset, size)) = certificate_table(bytes) else {
        return false;
    };
    let Some(table) = offset
        .checked_add(size)
        .and_then(|end| bytes.get(offset..end))
    else {
        return false;
    };
    let Some((issuer, serial)) = signer_id(cert) else {
        return false;
    };
    // IssuerAndSerialNumber ::= SEQUENCE { issuer Name, serialNumber }:
    // the issuer directly followed by the serial, inside one SEQUENCE, as
    // a signer record has it. (A certificate in the same table holds them
    // the other way round, serial first, so it can't match by accident.)
    let mut sid = vec![0x30];
    der_length(issuer.len() + serial.len(), &mut sid);
    sid.extend_from_slice(issuer);
    sid.extend_from_slice(serial);
    size > 0 && contains(table, &sid)
}

/// A DER length, appended to `out`.
fn der_length(len: usize, out: &mut Vec<u8>) {
    if len < 0x80 {
        out.push(len as u8);
        return;
    }
    let bytes: Vec<u8> = len
        .to_be_bytes()
        .into_iter()
        .skip_while(|b| *b == 0)
        .collect();
    out.push(0x80 | bytes.len() as u8);
    out.extend(bytes);
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// One DER element at the start of `b`: (header length, content length).
fn der_element(b: &[u8]) -> Option<(usize, usize)> {
    let first = *b.get(1)? as usize;
    if first < 0x80 {
        return Some((2, first));
    }
    let count = first & 0x7f;
    if count == 0 || count > 4 {
        return None;
    }
    let mut len = 0usize;
    for i in 0..count {
        len = (len << 8) | *b.get(2 + i)? as usize;
    }
    Some((2 + count, len))
}

/// Splits off the first DER element (tag, length and content) of `b`.
fn der_take(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let (head, len) = der_element(b)?;
    let end = head.checked_add(len)?;
    Some((b.get(..end)?, b.get(end..)?))
}

/// The contents of a DER element.
fn der_inside(element: &[u8]) -> Option<&[u8]> {
    let (head, len) = der_element(element)?;
    element.get(head..head + len)
}

/// A certificate's issuer name and serial number, each as its whole DER
/// element: what a signature's "issuer and serial number" holds, byte for
/// byte.
fn signer_id(cert: &[u8]) -> Option<(&[u8], &[u8])> {
    if cert.first()? != &0x30 {
        return None;
    }
    let (tbs, _) = der_take(der_inside(cert)?)?;
    let mut rest = der_inside(tbs)?;
    // [0] version, only present from version 2 on.
    if rest.first()? == &0xa0 {
        rest = der_take(rest)?.1;
    }
    let (serial, rest) = der_take(rest)?;
    if serial.first()? != &0x02 {
        return None;
    }
    let (_algorithm, rest) = der_take(rest)?;
    let (issuer, _) = der_take(rest)?;
    if issuer.first()? != &0x30 {
        return None;
    }
    Some((issuer, serial))
}

/// The first certificate in a PEM file, decoded.
fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .skip_while(|l| !l.starts_with("-----BEGIN CERTIFICATE-----"))
        .skip(1)
        .take_while(|l| !l.starts_with("-----END"))
        .collect::<Vec<_>>()
        .concat();
    base64(&body)
}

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
    let clean: Vec<u8> = text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
        .collect();
    if clean.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in clean {
        acc = (acc << 6) | value(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Whether the computer has a TPM the system can see. GRUB set up for your
/// own keys (no shim) can only start Linux with Secure Boot on when it has
/// one: its TPM module is what accepts the kernel GRUB loads (the firmware
/// then checks the kernel's signature). Without a TPM, GRUB 2.12 refuses
/// every kernel with "verification requested but nobody cares".
pub fn has_tpm(root: &Path) -> bool {
    root.join("sys/class/tpm/tpm0").exists()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn your_keys_means_the_firmware_has_your_certificate() {
        let denied = || Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        let cert = b"CERT".to_vec();
        let db_with = b"\x07\x00\x00\x00..MSFT..CERT..".to_vec();
        let db_without = b"\x07\x00\x00\x00..MSFT..".to_vec();
        assert_eq!(
            own_keys(Some(cert.clone()), Some(db_with), Ok(true)),
            Some(true)
        );
        assert_eq!(
            own_keys(Some(cert.clone()), Some(db_without), Ok(true)),
            Some(false)
        );
        assert_eq!(own_keys(Some(cert), None, Ok(true)), None, "db unreadable");
        assert_eq!(
            own_keys(None, None, Ok(false)),
            Some(false),
            "no keys were ever made"
        );
        assert_eq!(
            own_keys(None, None, denied()),
            None,
            "as your user, no public copy"
        );
    }

    /// A minimal PE32+ header with a certificate table of `cert_size` bytes.
    pub(crate) fn pe(cert_size: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[0..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let optional = 0x80 + 24;
        b[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        let cert = optional + 112 + 4 * 8;
        b[cert..cert + 4].copy_from_slice(&0x180u32.to_le_bytes());
        b[cert + 4..cert + 8].copy_from_slice(&cert_size.to_le_bytes());
        b
    }

    /// A test db certificate, as sbctl writes it (a public certificate,
    /// made for these tests only).
    pub(crate) const OWN: &str = "-----BEGIN CERTIFICATE-----\nMIIBjTCCATOgAwIBAgIUaewyK7TSJBEqxlcNkMP9jOtIQ+QwCgYIKoZIzj0EAwIw\nHDEaMBgGA1UEAwwRQnVubnkgdGVzdCBkYiBrZXkwHhcNMjYxMjE2MDUyNTI4WhcN\nMzYxMjEzMDUyNTI4WjAcMRowGAYDVQQDDBFCdW5ueSB0ZXN0IGRiIGtleTBZMBMG\nByqGSM49AgEGCCqGSM49AwEHA0IABIVaDhZY2I9Q+gTkdZYr4jXxZy6se5EES1NN\nI3aThiMMeoXM+r+FIWIg83DXwYFaDhDLPAx9yMQU+vO4d7SZ0RijUzBRMB0GA1Ud\nDgQWBBT3YD99P3CyrSD6mnWkY+9SOg0hezAfBgNVHSMEGDAWgBT3YD99P3CyrSD6\nmnWkY+9SOg0hezAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCICuH\nk5qGGGPu7MTj+Pi+Q/P7VrPvzyzHNrCJhd7BFxw+AiEAkM1ZdpC3lb6OoQNsCEf7\n7P1oIM20eYszLL0dtTB220w=\n-----END CERTIFICATE-----";
    /// Someone else's (like a kernel signed when its package was built).
    pub(crate) const OTHER: &str = "-----BEGIN CERTIFICATE-----\nMIIBgjCCASmgAwIBAgIUdVuQFMyfivNvmiWbkTvHZGBDddMwCgYIKoZIzj0EAwIw\nFzEVMBMGA1UEAwwMU29tZW9uZSBlbHNlMB4XDTI2MTIxNjA1MjUyOFoXDTM2MTIx\nMzA1MjUyOFowFzEVMBMGA1UEAwwMU29tZW9uZSBlbHNlMFkwEwYHKoZIzj0CAQYI\nKoZIzj0DAQcDQgAEWZfybzjVsmscZ3L2kM3HWXsDsxEbncK7Tgp9dTSzpX7JBcXs\nydy9cOdaK61Yw06YdUEfSM40tFYNT0yTaoOPxaNTMFEwHQYDVR0OBBYEFP8WNMLd\nAzaNaAXofBEYyCHjIbY0MB8GA1UdIwQYMBaAFP8WNMLdAzaNaAXofBEYyCHjIbY0\nMA8GA1UdEwEB/wQFMAMBAf8wCgYIKoZIzj0EAwIDRwAwRAIgYPs06Hqz3+0EUIzZ\nxIIRbNSi7ifVqBah4+Q1VtyOshYCICadtPB0vB0/s7hyPlf4+tFMhuCFO9p4NhuH\n5L3O5Y7q\n-----END CERTIFICATE-----";

    /// A PE32+ file whose certificate table holds a signature naming the
    /// signer the way PKCS#7 does (issuer and serial number), and padding.
    pub(crate) fn pe_signed_with(cert_pem: &str) -> Vec<u8> {
        let der = pem_to_der(cert_pem).unwrap();
        let (issuer, serial) = signer_id(&der).unwrap();
        let mut id = vec![0x30, (issuer.len() + serial.len()) as u8];
        id.extend_from_slice(issuer);
        id.extend_from_slice(serial);
        // WIN_CERTIFICATE: length, revision 2.0, type PKCS#7, then the data.
        let mut blob = vec![0u8; 8];
        blob.extend_from_slice(b"pkcs7 signed data around it:");
        blob.extend_from_slice(&id);
        blob.extend_from_slice(&[0u8; 16]);
        let len = blob.len() as u32;
        blob[0..4].copy_from_slice(&len.to_le_bytes());
        blob[4..6].copy_from_slice(&0x0200u16.to_le_bytes());
        blob[6..8].copy_from_slice(&0x0002u16.to_le_bytes());
        let mut b = pe(0);
        let at = b.len() as u32;
        let cert = 0x80 + 24 + 112 + 4 * 8;
        b[cert..cert + 4].copy_from_slice(&at.to_le_bytes());
        b[cert + 4..cert + 8].copy_from_slice(&len.to_le_bytes());
        b.extend_from_slice(&blob);
        b
    }

    #[test]
    fn reads_a_certificates_issuer_and_serial_number() {
        let der = pem_to_der(OWN).unwrap();
        assert_eq!(der[0], 0x30);
        let (issuer, serial) = signer_id(&der).unwrap();
        assert_eq!(serial[0], 0x02);
        assert_eq!(issuer[0], 0x30);
        assert!(contains(issuer, b"Bunny test db key"));
        assert!(signer_id(b"not a certificate").is_none());
        assert!(pem_to_der("no pem here").is_none());
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64("TWFu").unwrap(), b"Man");
        assert_eq!(base64("TWE=").unwrap(), b"Ma");
        assert_eq!(base64("TQ==").unwrap(), b"M");
        assert!(base64("!!!!").is_none());
    }

    /// A kernel signed by someone else counts as not signed by you: the
    /// firmware refuses it once only your keys and Microsoft's are in.
    #[test]
    fn tells_your_signature_from_someone_elses() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("var/lib/sbctl/keys/db")).unwrap();
        std::fs::write(r.join(DB_CERT), OWN).unwrap();
        assert!(own_certificate(r).is_some());
        let file = |name: &str, bytes: &[u8]| {
            let p = r.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let yours = file("yours", &pe_signed_with(OWN));
        let theirs = file("theirs", &pe_signed_with(OTHER));
        let unsigned = file("unsigned", &pe(0));
        assert!(signed_by_you(r, &yours));
        assert!(!signed_by_you(r, &theirs));
        assert!(is_signed(&theirs), "it is signed, only not by you");
        assert!(!signed_by_you(r, &unsigned));
        assert!(!signed_by_you(r, &r.join("missing")));
        // A certificate table pointing past the end of the file.
        let mut broken = pe_signed_with(OWN);
        broken.truncate(broken.len() - 10);
        assert!(!signed_by_you(r, &file("broken", &broken)));
    }

    /// Fix 14: the kernels in /boot the firmware won't start once your
    /// keys are in: unsigned, or signed by someone else.
    #[test]
    fn finds_the_kernels_not_signed_with_your_key() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("boot")).unwrap();
        std::fs::write(
            r.join("boot/vmlinuz-6.18.10-gentoo-dist"),
            pe_signed_with(OWN),
        )
        .unwrap();
        // No certificate to compare with: can't tell.
        assert_eq!(kernels_not_yours(r), None);
        // As your user: bunny's public copy is enough.
        std::fs::create_dir_all(r.join("var/lib/bunny/secure-boot")).unwrap();
        std::fs::write(r.join(PUBLIC_CERT), OWN).unwrap();
        assert_eq!(kernels_not_yours(r), Some(vec![]));
        std::fs::write(r.join("boot/vmlinuz-6.18.11-gentoo-dist"), pe(0)).unwrap();
        std::fs::write(
            r.join("boot/vmlinuz-6.18.12-gentoo-dist-bin"),
            pe_signed_with(OTHER),
        )
        .unwrap();
        // Not kernels: left alone.
        std::fs::write(r.join("boot/initramfs-6.18.11-gentoo-dist.img"), b"x").unwrap();
        std::fs::write(r.join("boot/System.map-6.18.11-gentoo-dist"), b"x").unwrap();
        assert_eq!(
            kernels_not_yours(r),
            Some(vec![
                "vmlinuz-6.18.11-gentoo-dist".to_string(),
                "vmlinuz-6.18.12-gentoo-dist-bin".to_string(),
            ])
        );
    }

    /// /boot that can't be read (an encrypted install, as your user) isn't
    /// "no kernels" and isn't "all unsigned": it's unknown.
    #[test]
    fn an_unreadable_boot_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("var/lib/bunny/secure-boot")).unwrap();
        std::fs::write(r.join(PUBLIC_CERT), OWN).unwrap();
        // (A /boot only root can read gives the same error as a missing
        // one; tests may run as root, so permissions can't stand in here.)
        assert_eq!(kernels_not_yours(r), None, "no /boot to read");
    }

    /// Without your certificate (unreadable, or never made) nothing counts
    /// as yours: enroll stops instead of guessing.
    #[test]
    fn without_your_certificate_nothing_counts_as_yours() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::write(r.join("theirs"), pe_signed_with(OTHER)).unwrap();
        std::fs::write(r.join("yours"), pe_signed_with(OWN)).unwrap();
        assert!(!signed_by_you(r, &r.join("theirs")));
        assert!(!signed_by_you(r, &r.join("yours")));
        std::fs::create_dir_all(r.join("var/lib/sbctl/keys/db")).unwrap();
        std::fs::write(r.join(DB_CERT), "garbage").unwrap();
        assert!(own_certificate(r).is_none());
        assert!(!signed_by_you(r, &r.join("yours")));
    }

    /// Real files, checked by hand: `BUNNY_SB_CERT=db.pem
    /// BUNNY_SB_YOURS=a.efi BUNNY_SB_THEIRS=b.efi cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn real_signed_files() {
        let cert = std::env::var("BUNNY_SB_CERT").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("var/lib/sbctl/keys/db")).unwrap();
        std::fs::copy(cert, r.join(DB_CERT)).unwrap();
        let yours = std::env::var("BUNNY_SB_YOURS").unwrap();
        let theirs = std::env::var("BUNNY_SB_THEIRS").unwrap();
        assert!(signed_by_you(r, Path::new(&yours)), "{yours}");
        assert!(!signed_by_you(r, Path::new(&theirs)), "{theirs}");
        assert!(is_signed(Path::new(&theirs)));
    }

    #[test]
    fn sees_a_tpm() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!has_tpm(dir.path()));
        std::fs::create_dir_all(dir.path().join("sys/class/tpm/tpm0")).unwrap();
        assert!(has_tpm(dir.path()));
    }

    #[test]
    fn tells_signed_efi_programs_from_unsigned_ones() {
        assert!(pe_has_signature(&pe(0x40)));
        assert!(!pe_has_signature(&pe(0)));
        assert!(!pe_has_signature(b"half-written"));
        assert!(!pe_has_signature(b""));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("grubx64.efi"), pe(0x40)).unwrap();
        assert!(is_signed(&dir.path().join("grubx64.efi")));
        assert!(!is_signed(&dir.path().join("missing.efi")));
    }

    /// A fake root whose firmware has Secure Boot on with your keys (the
    /// test certificate) in its db, and bunny's public copy of it.
    pub(crate) fn firmware_with_your_keys(root: &Path) {
        efivar(root, "SecureBoot", 1);
        efivar(root, "SetupMode", 0);
        let mut db = vec![7, 0, 0, 0];
        db.extend_from_slice(&pem_to_der(OWN).unwrap());
        std::fs::write(
            root.join("sys/firmware/efi/efivars")
                .join(format!("db-{IMAGE_SECURITY}")),
            db,
        )
        .unwrap();
        std::fs::create_dir_all(root.join("var/lib/bunny/secure-boot")).unwrap();
        std::fs::write(root.join(PUBLIC_CERT), OWN).unwrap();
    }

    fn efivar(root: &Path, name: &str, value: u8) {
        let dir = root.join("sys/firmware/efi/efivars");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}-{GLOBAL}")), [6, 0, 0, 0, value]).unwrap();
    }

    #[test]
    fn legacy_bios_has_no_secure_boot() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()), State::Legacy);
        assert!(read(root.path())
            .status_line(false)
            .1
            .contains("legacy BIOS"));
    }

    #[test]
    fn reads_the_firmware_variables() {
        let root = tempfile::tempdir().unwrap();
        efivar(root.path(), "SecureBoot", 0);
        efivar(root.path(), "SetupMode", 1);
        let s = read(root.path());
        assert_eq!(
            s,
            State::Uefi {
                on: Some(false),
                setup_mode: Some(true),
                own_keys: Some(false)
            }
        );
        let (mark, text, more) = s.status_line(false);
        assert_eq!(mark, "·");
        assert!(text.contains("Setup Mode"), "{text}");
        assert!(more.unwrap().contains("bunny secure-boot enroll"));

        efivar(root.path(), "SecureBoot", 1);
        efivar(root.path(), "SetupMode", 0);
        std::fs::create_dir_all(root.path().join("var/lib/sbctl/keys/db")).unwrap();
        std::fs::write(root.path().join("var/lib/sbctl/keys/db/db.key"), "").unwrap();
        // sbctl's keys alone don't make it "yours": the firmware must have
        // your certificate.
        let (mark, text, more) = read(root.path()).status_line(false);
        assert_eq!((mark, text.as_str()), ("✓", "on"));
        assert!(
            more.unwrap().contains("as root"),
            "can't tell without the certificate"
        );
        // As your user: bunny's public copy, compared with the firmware's db.
        std::fs::create_dir_all(root.path().join("var/lib/bunny/secure-boot")).unwrap();
        std::fs::write(root.path().join(PUBLIC_CERT), OWN).unwrap();
        let der = pem_to_der(OWN).unwrap();
        let mut db = vec![7, 0, 0, 0];
        db.extend_from_slice(b"signature list header");
        db.extend_from_slice(&der);
        std::fs::write(
            root.path()
                .join("sys/firmware/efi/efivars")
                .join(format!("db-{IMAGE_SECURITY}")),
            &db,
        )
        .unwrap();
        let (mark, text, more) = read(root.path()).status_line(false);
        assert_eq!(
            (mark, text.as_str(), more),
            ("✓", "on, with your own keys (sbctl)", None)
        );
    }

    /// bunny refuses `secure_boot = true` with Limine, so status mustn't
    /// suggest it there.
    #[test]
    fn with_limine_the_advice_is_not_grubs() {
        let uefi = |on, own_keys| State::Uefi {
            on: Some(on),
            setup_mode: Some(!on),
            own_keys,
        };
        let (mark, text, note) = uefi(false, Some(false)).status_line(true);
        assert_eq!(mark, "·");
        assert!(text.starts_with("off"), "{text}");
        let note = note.unwrap();
        assert!(note.contains("starts with Limine"), "{note}");
        assert!(!note.contains("secure_boot = true"), "{note}");
        assert!(!note.contains("enroll"), "{note}");

        // On: the ✓ stays, and says how far it goes.
        let (mark, text, note) = uefi(true, Some(true)).status_line(true);
        assert_eq!(
            (mark, text.as_str()),
            ("✓", "on, with your own keys (sbctl)")
        );
        assert!(note.unwrap().contains("only Limine itself"));
        // Whose keys can't be told: that comes first.
        let (_, _, note) = uefi(true, None).status_line(true);
        assert!(note.unwrap().contains("as root"));
    }

    #[test]
    fn uefi_without_the_variable() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("sys/firmware/efi")).unwrap();
        assert!(read(root.path())
            .status_line(false)
            .1
            .contains("doesn't say"));
    }
}
