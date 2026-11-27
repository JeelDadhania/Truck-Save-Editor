//! Profile folder operations: info, rename, clone, company name.

use super::Result;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Serialize, Clone)]
pub struct ProfileInfo {
    pub name: String,
    pub company: String,
    pub creation_time: i64,
}

/// Folder name the game uses for a profile: UTF-8 bytes as upper-case hex.
pub fn hex_name(name: &str) -> String {
    name.bytes().map(|b| format!("{b:02X}")).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 20 {
        return Err("name must be 1-20 characters".into());
    }
    if n.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
        return Err("name cannot contain quotes, backslashes or control characters".into());
    }
    Ok(n.to_string())
}

fn load_profile(dir: &Path) -> Result<sii::Sii> {
    let bytes = fs::read(dir.join("profile.sii")).map_err(|e| format!("cannot read profile.sii: {e}"))?;
    sii::read(&bytes)
}

/// Back up profile.sii, then write the edited one.
fn save_profile(dir: &Path, s: &sii::Sii) -> Result<()> {
    let f = dir.join("profile.sii");
    fs::copy(&f, dir.join(format!("profile.sii.backup-{}", now()))).map_err(|e| format!("backup failed: {e}"))?;
    fs::write(&f, s.to_text()).map_err(|e| format!("write failed: {e}"))
}

fn unquote(s: &str) -> String {
    s.trim_matches('"').to_string()
}

pub fn profile_info(dir: &Path) -> Result<ProfileInfo> {
    let s = load_profile(dir)?;
    let u = s.unit("user_profile").ok_or("profile.sii has no user_profile block")?;
    Ok(ProfileInfo {
        name: unquote(u.get("profile_name").unwrap_or("")),
        company: unquote(u.get("company_name").unwrap_or("")),
        creation_time: u.get_i64("creation_time").unwrap_or(0),
    })
}

pub fn set_company(dir: &Path, company: &str) -> Result<()> {
    let company = check_name(company)?;
    let mut s = load_profile(dir)?;
    s.unit_mut("user_profile").ok_or("profile.sii has no user_profile block")?.set("company_name", format!("\"{company}\""));
    save_profile(dir, &s)
}

fn copy_dir(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if skip(&p) {
            continue;
        }
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t, skip)?;
        } else {
            fs::copy(&p, &t).map_err(|e| format!("copy failed: {e}"))?;
        }
    }
    Ok(())
}

fn sibling(dir: &Path, name: &str) -> Result<PathBuf> {
    let target = dir.parent().ok_or("bad profile path")?.join(hex_name(name));
    if target.exists() {
        return Err("a profile with that name already exists".into());
    }
    Ok(target)
}

/// Rename: move the folder to the new hex name, then update profile.sii. Rolls back on failure.
pub fn rename_profile(dir: &Path, new_name: &str) -> Result<PathBuf> {
    let name = check_name(new_name)?;
    let target = sibling(dir, &name)?;
    fs::rename(dir, &target).map_err(|e| format!("cannot rename folder (is the game closed?): {e}"))?;
    let r = load_profile(&target).and_then(|mut s| {
        s.unit_mut("user_profile").ok_or("profile.sii has no user_profile block")?.set("profile_name", format!("\"{name}\""));
        save_profile(&target, &s)
    });
    if let Err(e) = r {
        let _ = fs::rename(&target, dir);
        return Err(e);
    }
    Ok(target)
}

/// Clone a profile. `full` copies every save; otherwise only the autosave.
pub fn clone_profile(dir: &Path, new_name: &str, full: bool) -> Result<PathBuf> {
    let name = check_name(new_name)?;
    let target = sibling(dir, &name)?;
    let result = (|| -> Result<()> {
        fs::create_dir_all(target.join("save")).map_err(|e| e.to_string())?;
        for e in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let keep = matches!(n.as_str(), "avatar.png" | "profile.sii" | "controls.sii" | "config.cfg" | "config_local.cfg") || n.starts_with("gearbox_layout_");
            if keep && e.path().is_file() {
                fs::copy(e.path(), target.join(&n)).map_err(|e| format!("copy failed: {e}"))?;
            }
        }
        // inside saves, only these files are copied (skip everything else)
        let skip = |p: &Path| p.is_file() && !matches!(p.file_name().and_then(|n| n.to_str()), Some("game.sii" | "info.sii" | "preview.tga" | "preview.mat" | "preview.tobj"));
        if full {
            copy_dir(&dir.join("save"), &target.join("save"), &skip)?;
        } else if dir.join("save").join("autosave").is_dir() {
            copy_dir(&dir.join("save").join("autosave"), &target.join("save").join("autosave"), &skip)?;
        }
        let mut s = load_profile(&target)?;
        let u = s.unit_mut("user_profile").ok_or("profile.sii has no user_profile block")?;
        u.set("profile_name", format!("\"{name}\""));
        u.set("creation_time", now());
        save_profile(&target, &s)
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&target);
        return Err(e);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("tse-test-{tag}-{}", now()));
        let p = root.join(hex_name("Old"));
        fs::create_dir_all(p.join("save/autosave")).unwrap();
        fs::create_dir_all(p.join("save/1")).unwrap();
        fs::write(p.join("profile.sii"), "SiiNunit\n{\nuser_profile : _nameless.1 {\n profile_name: \"Old\"\n company_name: \"Co\"\n creation_time: 5\n}\n}\n").unwrap();
        fs::write(p.join("config.cfg"), "x").unwrap();
        fs::write(p.join("save/autosave/game.sii"), "g").unwrap();
        fs::write(p.join("save/autosave/junk.bin"), "j").unwrap();
        fs::write(p.join("save/1/game.sii"), "g").unwrap();
        p
    }

    #[test]
    fn hex() {
        assert_eq!(hex_name("Ambani"), "416D62616E69");
    }

    #[test]
    fn info_and_company() {
        let p = fixture("info");
        assert_eq!(profile_info(&p).unwrap().company, "Co");
        set_company(&p, "New Co").unwrap();
        assert_eq!(profile_info(&p).unwrap().company, "New Co");
        assert!(set_company(&p, "bad\"name").is_err());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn rename_moves_folder_and_updates_name() {
        let p = fixture("ren");
        let n = rename_profile(&p, "Fresh").unwrap();
        assert!(!p.exists());
        assert_eq!(n.file_name().unwrap().to_string_lossy(), hex_name("Fresh"));
        assert_eq!(profile_info(&n).unwrap().name, "Fresh");
        assert!(n.join("save/1/game.sii").is_file());
        assert!(rename_profile(&n, "").is_err());
        fs::remove_dir_all(n.parent().unwrap()).unwrap();
    }

    #[test]
    fn clone_copies_selected_and_leaves_original() {
        let p = fixture("clone");
        let c = clone_profile(&p, "Copy", false).unwrap();
        assert!(p.join("profile.sii").is_file());
        assert_eq!(profile_info(&c).unwrap().name, "Copy");
        assert!(c.join("save/autosave/game.sii").is_file());
        assert!(!c.join("save/autosave/junk.bin").exists());
        assert!(!c.join("save/1").exists());
        assert!(c.join("config.cfg").is_file());
        assert!(clone_profile(&p, "Copy", false).is_err(), "duplicate name rejected");
        let f = clone_profile(&p, "Full", true).unwrap();
        assert!(f.join("save/1/game.sii").is_file());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
