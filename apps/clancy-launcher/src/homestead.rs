//! Homestead (13 purchasable homes), downloaded only when the player
//! turns its switch on.
//!
//! Source and licence, checked 2026-12-19: the author's own project
//! page, seven/homestead on GTA HUB
//! (<https://git.gtahub.st/seven/homestead>), release 0.2.0-rc.20.
//! Its LICENSE.md allows downloading Homestead from that project and
//! using it free of charge for one's own play; uploading, mirroring or
//! passing it on elsewhere needs written permission, so Mixed never
//! bundles or mirrors it — the switch fetches the release ZIP from the
//! project itself, at the player's click, like the other runtime
//! downloads. The guide's manual route is the one used here: extract
//! `Homestead-<version>.zip` into the launcher's `mods` folder so
//! `homestead.dll` and the `Homestead` folder sit directly in `mods`
//! (the unsigned setup app is never downloaded or run). The ZIP is
//! checked against the same release's `SHA256SUMS.txt` before anything
//! is extracted, and only those two entries are copied in — an existing
//! `Homestead` folder's extra files (home packs, pictures) are kept.
//!
//! Compatibility stays declared, not proven: Homestead has run with
//! LarpCity 1.3.1 NVIDIA, larp-more-better 0.6.2/0.6.3, Vodka
//! 0.7.6/0.7.7, Vodka RDNA 1.4.1 and VIctory Bogdy 2.5.0 on the Xbox
//! Series 1.0.2.1 build, tests on NVIDIA graphics; Mixed on AMD is not
//! in that list. The caller backs the saves up before installing, as
//! the release candidate's own note asks.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::update::Progress;

pub const VERSION: &str = "0.2.0-rc.20";
pub const PAGE: &str = "https://git.gtahub.st/seven/homestead";
const ZIP_NAME: &str = "Homestead-0.2.0-rc.20.zip";
const ZIP_URL: &str = "https://git.gtahub.st/seven/homestead/releases/download/v0.2.0-rc.20/Homestead-0.2.0-rc.20.zip";
const SUMS_URL: &str =
    "https://git.gtahub.st/seven/homestead/releases/download/v0.2.0-rc.20/SHA256SUMS.txt";

/// The SHA-256 `sums` (a `SHA256SUMS.txt`) lists for `name`, where it
/// lists one: `<64 hex>  <name>` a line, the name possibly `*`-marked.
pub fn listed_sha(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sha, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name && sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sha.to_ascii_uppercase())
    })
}

/// Downloads the official ZIP, checks it against the release's
/// `SHA256SUMS.txt`, and installs `homestead.dll` + the `Homestead`
/// folder into `mods_dir`. The saves backup is the caller's, done
/// before this is called; a failed check installs nothing.
pub fn install(mods_dir: &Path, progress: &Progress) -> Result<Vec<String>> {
    let say = |s: String| {
        if let Ok(mut p) = progress.lock() {
            *p = s;
        }
    };
    say(format!(
        "Homestead {VERSION}: checking the official release"
    ));
    let sums = clancy_net::text(SUMS_URL).with_context(|| format!("downloading {SUMS_URL}"))?;
    let want = listed_sha(&sums, ZIP_NAME)
        .with_context(|| format!("the official SHA256SUMS.txt lists no {ZIP_NAME}"))?;
    let temp = std::env::temp_dir().join("mixed-homestead");
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp)?;
    let zip = temp.join(ZIP_NAME);
    say(format!("Homestead {VERSION}: downloading"));
    clancy_net::download(ZIP_URL, &zip, |got, total| {
        if let Some(total) = total.filter(|t| *t > 0) {
            say(format!("Homestead {VERSION}: {} %", got * 100 / total));
        }
    })?;
    let got = clancy_net::sha256_file(&zip)?;
    if got != want {
        bail!(
            "{ZIP_NAME} failed its SHA-256 check against the official SHA256SUMS.txt: nothing installed"
        );
    }
    say(format!("Homestead {VERSION}: installing"));
    let extracted = temp.join("x");
    clancy_net::unzip(&zip, &extracted, &["homestead.dll".to_owned(), "Homestead".to_owned()])?;
    let lines = install_extracted(&extracted, mods_dir)?;
    let _ = std::fs::remove_dir_all(&temp);
    Ok(lines)
}

/// The extracted release into `mods_dir`: only `homestead.dll` and the
/// `Homestead` folder, copied over what is there (extra files already
/// in the folder are kept), and a stale `homestead.dll.off` removed so
/// exactly one copy can load. Anything else in the ZIP is ignored.
pub fn install_extracted(extracted: &Path, mods_dir: &Path) -> Result<Vec<String>> {
    let dll = extracted.join("homestead.dll");
    let folder = extracted.join("Homestead");
    if !dll.is_file() || !folder.is_dir() {
        bail!(
            "the Homestead {VERSION} ZIP does not hold homestead.dll and the Homestead folder: nothing installed"
        );
    }
    std::fs::create_dir_all(mods_dir)
        .with_context(|| format!("creating {}", mods_dir.display()))?;
    copy_tree(&folder, &mods_dir.join("Homestead"))?;
    std::fs::copy(&dll, mods_dir.join("homestead.dll"))
        .with_context(|| format!("copying homestead.dll into {}", mods_dir.display()))?;
    let off = mods_dir.join("homestead.dll.off");
    if off.is_file() {
        std::fs::remove_file(&off)
            .with_context(|| format!("removing the stale {}", off.display()))?;
    }
    Ok(vec![format!(
        "Homestead {VERSION}: homestead.dll and the Homestead folder in {}",
        mods_dir.display()
    )])
}

/// `from` copied over `to`, file by file; links are refused, and files
/// only in `to` stay (the player's home packs and pictures).
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let dest: PathBuf = to.join(entry.file_name());
        if kind.is_symlink() {
            bail!("{} is a link: not copied", entry.path().display());
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &dest).with_context(|| {
                format!("copying {} into {}", entry.path().display(), to.display())
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mixed-homestead-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_official_sums_line_is_read_for_the_zip_only() {
        let sha = "a".repeat(64);
        let sums = format!("{sha}  Homestead.exe\n{} *{ZIP_NAME}\n", "B".repeat(64));
        assert_eq!(
            listed_sha(&sums, ZIP_NAME).as_deref(),
            Some(&*"B".repeat(64))
        );
        assert_eq!(
            listed_sha(&sums, "Homestead.exe").as_deref(),
            Some(&*"A".repeat(64))
        );
        assert_eq!(listed_sha(&sums, "other.zip"), None);
        assert_eq!(
            listed_sha("short  Homestead-0.2.0-rc.20.zip", ZIP_NAME),
            None
        );
        assert!(ZIP_URL.ends_with(ZIP_NAME) && ZIP_URL.contains(VERSION));
    }

    #[test]
    fn only_the_dll_and_folder_install_and_extras_are_kept() {
        let d = scratch("install");
        let (x, mods) = (d.join("x"), d.join("mods"));
        std::fs::create_dir_all(x.join("Homestead").join("Artwork")).unwrap();
        std::fs::write(x.join("homestead.dll"), b"dll").unwrap();
        std::fs::write(x.join("Homestead").join("GUIDE.md"), b"guide").unwrap();
        std::fs::write(x.join("Homestead").join("Artwork").join("a.jpg"), b"art").unwrap();
        std::fs::write(x.join("Homestead.exe"), b"setup, never installed").unwrap();
        std::fs::create_dir_all(mods.join("Homestead")).unwrap();
        std::fs::write(mods.join("Homestead").join("mine.pack"), b"player").unwrap();
        std::fs::write(mods.join("homestead.dll.off"), b"old").unwrap();
        install_extracted(&x, &mods).unwrap();
        assert_eq!(std::fs::read(mods.join("homestead.dll")).unwrap(), b"dll");
        assert!(!mods.join("homestead.dll.off").exists(), "one copy only");
        assert!(
            !mods.join("Homestead.exe").exists(),
            "the setup is never installed"
        );
        assert_eq!(
            std::fs::read(mods.join("Homestead").join("mine.pack")).unwrap(),
            b"player"
        );
        assert!(
            mods.join("Homestead")
                .join("Artwork")
                .join("a.jpg")
                .is_file()
        );
        // A ZIP without the two entries installs nothing.
        let empty = scratch("empty");
        assert!(install_extracted(&empty, &d.join("mods2")).is_err());
        assert!(!d.join("mods2").join("homestead.dll").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
