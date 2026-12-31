//! Older Mac apps kept a second identity alongside the command's. Both clients
//! now pick the same home unless doing so would abandon an existing identity.
use crate::R;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const APP: &str = "page.lastferry.app/ferry";
const CLI: &str = "ferry";

fn populated(home: &Path) -> R<bool> {
    let files = match fs::read_dir(home) {
        Ok(files) => files,
        Err(e)
            if e.kind() == ErrorKind::NotFound
                && fs::symlink_metadata(home).is_err_and(|e| e.kind() == ErrorKind::NotFound) =>
        {
            return Ok(false);
        }
        Err(e) => return Err(format!("I can't check {} for saved privacy choices: {e}", home.display()).into()),
    };
    for file in files {
        // Swift keeps the two folder bookmarks in the old location even when
        // the engine uses the command's home. Neither contains shelf choices.
        if !matches!(file?.file_name().to_str(), Some("comics" | "folder" | ".DS_Store")) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn choose(support: &Path, app: bool) -> R<PathBuf> {
    let (old, common) = (support.join(APP), support.join(CLI));
    Ok(if populated(&old)? && (app || !populated(&common)?) { old } else { common })
}

fn support(home: &Path) -> Option<&Path> {
    let base = if home.ends_with(APP) {
        home.parent()?.parent()?
    } else if home.ends_with(CLI) {
        home.parent()?
    } else {
        return None;
    };
    base.ends_with("Library/Application Support").then_some(base)
}

pub(super) fn app_home(home: PathBuf) -> R<PathBuf> {
    if home.ends_with(APP)
        && let Some(base) = support(&home)
    {
        return choose(base, true);
    }
    Ok(home)
}

/// Check again on open connections: an older app can start using the other home
/// while a server is already running. Never guess which privacy choices win.
pub(super) fn sharing(home: &Path) -> R<()> {
    let Some(base) = support(home) else { return Ok(()) };
    let other = base.join(if home.ends_with(APP) { CLI } else { APP });
    if populated(&other)? && (!home.try_exists()? || home.canonicalize()? != other.canonicalize()?) {
        return Err("Sharing stopped. Ferry found two Mac data folders. Keep both backed up and review your privacy choices before sharing again.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_clients_choose_the_same_home_without_merging_existing_ones() -> R<()> {
        let dir = std::env::temp_dir().join(format!("ferry-mac-homes-{}", getrandom::u64()?));
        let base = dir.join("Library/Application Support");
        let (old, common) = (base.join(APP), base.join(CLI));
        let both = || -> R<_> { Ok([app_home(old.clone())?, choose(&base, false)?]) };
        assert_eq!(both()?, [common.clone(), common.clone()]);
        fs::create_dir_all(&old)?;
        fs::write(old.join("comics"), "bookmark")?;
        fs::create_dir_all(&common)?;
        fs::write(common.join("yours.db"), "cli")?;
        assert_eq!(both()?, [common.clone(), common.clone()]);
        sharing(&common)?;
        // An app keeps files of its own in the folder it was given. In the other one, a single new file wins, and the next
        // start opens an empty shelf.
        fs::write(app_home(old.clone())?.join("online.json"), "{}")?;
        assert_eq!(both()?, [common.clone(), common.clone()]);
        fs::write(old.join("online.json"), "{}")?;
        assert_eq!(both()?, [old.clone(), common.clone()]);
        for home in [&old, &common] {
            fs::remove_file(home.join("online.json"))?;
        }
        fs::write(old.join("yours.db"), "app")?;
        assert_eq!(both()?, [old.clone(), common.clone()]);
        assert!(sharing(&common).is_err() && sharing(&old).is_err());
        assert_eq!(fs::read(old.join("yours.db"))?, b"app");
        assert_eq!(fs::read(common.join("yours.db"))?, b"cli");
        fs::remove_file(common.join("yours.db"))?;
        assert_eq!(both()?, [old.clone(), old.clone()]);
        sharing(&old)?;
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
