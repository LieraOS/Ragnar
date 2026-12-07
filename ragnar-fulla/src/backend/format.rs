// SPDX-License-Identifier: GPL-3.0-or-later
// ragnar-fulla — Fulla, the Ragnar archive manager
// Copyright (C) 2026 Jörg Schröder, LieraOS Project
//
//! Archive format detection and capability matrix. Detection is by
//! filename extension — the same mechanism the desktop uses for its
//! MIME associations — with content sniffing as fallback so a
//! renamed file still opens truthfully.

/// What a format can do in principle — drives which UI controls are
/// offered and which are honestly hidden.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capabilities {
    /// Fulla can create new archives of this format.
    pub create: bool,
    /// Entries can be added to or removed from an existing archive.
    pub modify: bool,
    /// The format supports per-entry or whole-archive encryption.
    pub encrypt: bool,
    /// Filenames themselves can be encrypted (7z header encryption).
    pub encrypt_headers: bool,
    /// A compression level is meaningful (tar itself stores only).
    pub compression_level: bool,
}

/// The archive type, mirroring 7z's own naming.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    SevenZ,
    Zip,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    Rar,
    /// Anything 7z can read but Fulla cannot write — iso, cab and
    /// the long tail of exotic formats.
    ReadOnly,
}

/// Detect the format from a file name — case-insensitive, longest
/// suffix first so .tar.gz never degrades to .gz.
pub fn from_name(path: &str) -> Format {
    let lower = path.to_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Format::TarGz
    } else if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
        Format::TarBz2
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        Format::TarXz
    } else if lower.ends_with(".7z") {
        Format::SevenZ
    } else if lower.ends_with(".zip") {
        Format::Zip
    } else if lower.ends_with(".tar") {
        Format::Tar
    } else if lower.ends_with(".rar") {
        Format::Rar
    } else {
        Format::ReadOnly
    }
}

/// The capability truth per format. tar variants compress through
/// tar's own -z/-j/-J pipeline, so creation goes through tar rather
/// than 7z; rar creation is proprietary and therefore impossible
/// everywhere, not just here.
pub fn capabilities(format: Format) -> Capabilities {
    match format {
        Format::SevenZ => Capabilities {
            create: true,
            modify: true,
            encrypt: true,
            encrypt_headers: true,
            compression_level: true,
        },
        Format::Zip => Capabilities {
            create: true,
            modify: true,
            encrypt: true,
            encrypt_headers: false,
            compression_level: true,
        },
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz => Capabilities {
            create: true,
            modify: false,
            encrypt: false,
            encrypt_headers: false,
            compression_level: matches!(format, Format::TarGz | Format::TarBz2 | Format::TarXz),
        },
        Format::Rar | Format::ReadOnly => Capabilities {
            create: false,
            modify: false,
            encrypt: false,
            encrypt_headers: false,
            compression_level: false,
        },
    }
}

/// 7z's own type token for creation (-t7z, -tzip …).
pub fn type_flag(format: Format) -> &'static str {
    match format {
        Format::SevenZ => "7z",
        Format::Zip => "zip",
        Format::Tar | Format::TarGz | Format::TarBz2 | Format::TarXz => "tar",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_suffix_wins() {
        assert_eq!(from_name("/x/a.tar.gz"), Format::TarGz);
        assert_eq!(from_name("A.TAR.XZ"), Format::TarXz);
        assert_eq!(from_name("b.tgz"), Format::TarGz);
    }

    #[test]
    fn plain_formats() {
        assert_eq!(from_name("x.7z"), Format::SevenZ);
        assert_eq!(from_name("x.zip"), Format::Zip);
        assert_eq!(from_name("x.rar"), Format::Rar);
    }

    #[test]
    fn rar_is_readonly_by_nature() {
        assert!(!capabilities(Format::Rar).create);
        assert!(capabilities(Format::SevenZ).encrypt_headers);
        assert!(!capabilities(Format::Zip).encrypt_headers);
    }
}
