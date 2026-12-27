use std::path::Path;

const EXECUTABLE_TYPES: &[&str] = &[
    "app",
    "pkg",
    "mpkg",
    "dmg",
    "sparseimage",
    "sparsebundle",
    "mobileconfig",
    "configprofile",
    "command",
    "workflow",
    "action",
    "scpt",
    "scptd",
    "applescript",
    "osax",
    "bundle",
    "plugin",
    "prefpane",
    "saver",
    "kext",
    "dylib",
    "terminal",
    "inetloc",
    "webloc",
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "appx",
    "appxbundle",
    "appinstaller",
    "com",
    "bat",
    "cmd",
    "scr",
    "pif",
    "cpl",
    "control",
    "msc",
    "lnk",
    "url",
    "scf",
    "hta",
    "vbs",
    "vbe",
    "ws",
    "wsf",
    "wsh",
    "chm",
    "sct",
    "reg",
    "inf",
    "ins",
    "isp",
    "dll",
    "sys",
    "ps1",
    "psm1",
    "psd1",
    "ps1xml",
    "js",
    "jse",
    "mjs",
    "jar",
    "jnlp",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "apk",
    "deb",
    "rpm",
    "run",
    "appimage",
    "desktop",
    "flatpak",
    "flatpakref",
    "snap",
    "sh",
    "bash",
    "zsh",
    "ksh",
    "csh",
    "fish",
    "py",
    "pyw",
    "rb",
    "pl",
    "so",
    "crx",
    "xpi",
    "docm",
    "xlsm",
    "pptm",
    "xlam",
];

const EXECUTABLE_MIMES: &[&str] = &[
    "application/x-msdownload",
    "application/x-msdos-program",
    "application/x-msi",
    "application/vnd.microsoft.portable-executable",
    "application/x-executable",
    "application/x-pie-executable",
    "application/x-mach-binary",
    "application/x-apple-diskimage",
    "application/vnd.apple.installer+xml",
    "application/x-apple-aspen-config",
    "application/java-archive",
    "application/x-java-jnlp-file",
    "application/x-sh",
    "application/x-shellscript",
    "application/x-desktop",
    "application/x-debian-package",
    "application/vnd.debian.binary-package",
    "application/x-rpm",
    "application/x-sharedlib",
    "application/javascript",
    "text/javascript",
    "application/vnd.android.package-archive",
];

fn hidden(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}'
        )
}

pub(super) fn display_name(path: &str) -> String {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    name.chars()
        .map(|ch| if hidden(ch) { '�' } else { ch })
        .collect()
}

fn risky_name(name: &str) -> bool {
    if name.chars().any(hidden) || name.contains(':') {
        return true;
    }
    let lower = name.trim_end_matches([' ', '.']).to_ascii_lowercase();
    lower
        .split('.')
        .skip(1)
        .any(|part| EXECUTABLE_TYPES.contains(&part.trim()))
}

pub(super) fn needs_review(path: &str, suggested: &str, mime: &str, executable: bool) -> bool {
    let actual = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let media = mime.split(';').next().unwrap_or("").trim();
    executable
        || actual.is_empty()
        || risky_name(actual)
        || risky_name(suggested)
        || EXECUTABLE_MIMES
            .iter()
            .any(|kind| kind.eq_ignore_ascii_case(media))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_and_disguised_names_are_checked_on_both_sides_of_a_rename() {
        for name in [
            "notes.pdf.command",
            "invoice.PDF.EXE",
            "invoice.DMG   .",
            "Setup.pKg",
            "Config.mobileconfig",
            "run.sh",
            "report.txt.lnk",
            "demo.Js.pdf",
            "update.AppImage",
            "invoice.HTA",
            "update.MSIX",
            "schedule.ics.webloc",
            "photo.\u{202e}gpj",
            "slides\u{2066}pdf",
            "info\u{200b}txt",
            ".command",
            "hello\u{000a}.txt",
            "file.txt:script",
            "launch.desktop",
            "word.docm",
        ] {
            assert!(
                needs_review(&format!("/downloads/{name}"), "book.pdf", "", false),
                "{name:?}"
            );
            assert!(
                needs_review("/downloads/book.pdf", name, "", false),
                "{name:?}"
            );
        }
        for name in [
            "a.pdf",
            "book.2026.pdf",
            "кино.mp4",
            "図.png",
            "mix.zip",
            "a.tar.gz",
            "README",
        ] {
            assert!(!needs_review(
                &format!("/folder.app/{name}"),
                name,
                "application/octet-stream",
                false
            ));
        }
        assert_eq!(display_name("/folder/se\u{202e}cret.\nexe"), "se�cret.�exe");
    }

    #[test]
    fn risk_signals_are_independent() {
        for flags in 0..16 {
            let path = if flags & 1 != 0 {
                "/d/x.pkg"
            } else {
                "/d/x.pdf"
            };
            let name = if flags & 2 != 0 { "x.bat" } else { "x.pdf" };
            let mime = if flags & 4 != 0 {
                " Application/X-MSdownload ; name=x.pdf"
            } else {
                "application/pdf"
            };
            assert_eq!(needs_review(path, name, mime, flags & 8 != 0), flags != 0);
        }
    }
}
