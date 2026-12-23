use crate::{
    agents::Agent,
    db::{self, DB_ERR},
};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};
const OUT:&str="Choose an ordinary text file inside the agent folder. Links, devices and parent paths are blocked.";
const CHANGED: &str = "The file changed. Review its contents before continuing.";
const MAX: usize = 128 * 1024;
fn normal(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & 0x400 == 0)
}
pub fn folder(p: &Path) -> Result<String, String> {
    if !p.is_absolute()
        || !p.is_dir()
        || p.parent().is_none()
        || p.to_string_lossy().starts_with(['\\', '/'])
        || p.ancestors().any(|p| !normal(p))
    {
        return Err(OUT.into());
    }
    Ok(p.to_string_lossy().into_owned())
}
fn safe(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
    !part.starts_with('.')
        && !part.ends_with([' ', '.'])
        && !part.contains([':', '*', '?', '"', '<', '>', '|'])
        && !part.chars().any(char::is_control)
        && !matches!(
            stem.as_str(),
            "AUX"
                | "CON"
                | "NUL"
                | "PRN"
                | "CONOUT$"
                | "CONIN$"
                | "AUTH"
                | "CREDENTIALS"
                | "SECRETS"
                | "PASSWORDS"
                | "ID_RSA"
        )
        && !(stem.len() == 4 && (stem.starts_with("LPT") || stem.starts_with("COM")))
}
pub struct Target {
    pub path: PathBuf,
    _pins: Vec<fs::File>,
}
pub fn resolve(a: &Agent, name: &str, write: bool) -> Result<Target, String> {
    let root = PathBuf::from(
        a.workspace
            .as_ref()
            .ok_or("Choose a folder in Agents first.")?,
    );
    folder(&root)?;
    let mut p = root.clone();
    let mut pins = vec![];
    let pin = |p: &Path| {
        OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x02000000 | 0x00200000)
            .open(p)
            .map_err(|_| OUT)
    };
    for base in root.ancestors().filter(|v| v.parent().is_some()) {
        pins.push(pin(base)?);
    }
    let path = Path::new(name);
    if name.len() > 256 || name.trim() != name || name.is_empty() || name.ends_with(['\\', '/']) {
        return Err(OUT.into());
    }
    let mut parts = path.components().peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(s) = part else {
            return Err(OUT.into());
        };
        if !safe(&s.to_string_lossy()) {
            return Err(OUT.into());
        }
        p.push(s);
        if parts.peek().is_some() {
            pins.push(pin(&p)?);
            if !normal(&p) || !p.is_dir() {
                return Err(OUT.into());
            }
        }
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !(matches!(ext.as_str(), "md" | "txt")
        || !write
            && matches!(
                ext.as_str(),
                "csv"
                    | "rs"
                    | "py"
                    | "ts"
                    | "tsx"
                    | "css"
                    | "js"
                    | "html"
                    | "json"
                    | "toml"
                    | "yaml"
                    | "yml"
            ))
    {
        return Err(OUT.into());
    }
    if !fs::canonicalize(p.parent().ok_or(OUT)?)
        .map_err(|_| OUT)?
        .starts_with(fs::canonicalize(root).map_err(|_| OUT)?)
    {
        return Err(OUT.into());
    }
    if fs::symlink_metadata(&p).is_ok() && (!normal(&p) || !p.is_file()) {
        return Err(OUT.into());
    }
    Ok(Target {
        path: p,
        _pins: pins,
    })
}
pub fn read(t: &Target) -> Result<String, String> {
    let f = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(0x00200000)
        .open(&t.path)
        .map_err(|_| "Cannot open that file.")?;
    let meta = f.metadata().map_err(|_| OUT)?;
    if meta.file_attributes() & 0x400 != 0 || !meta.is_file() {
        return Err(OUT.into());
    }
    let mut s = String::new();
    f.take((MAX + 1) as u64)
        .read_to_string(&mut s)
        .map_err(|_| OUT)?;
    if s.len() > MAX || s.contains('\0') {
        return Err("Choose UTF-8 text under 128 KiB.".into());
    }
    Ok(s)
}
pub fn before(t: &Target) -> Result<Option<String>, String> {
    if t.path.try_exists().map_err(|_| OUT)? {
        Ok(Some(read(t)?))
    } else {
        Ok(None)
    }
}
fn replace(t: &Target, prior: Option<&str>, text: &str) -> Result<(), String> {
    if text.len() > MAX || text.contains('\0') {
        return Err("This document is too large.".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(t.path.parent().ok_or(OUT)?).map_err(|_| OUT)?;
    file.write_all(text.as_bytes()).map_err(|_| OUT)?;
    file.as_file().sync_all().map_err(|_| OUT)?;
    if before(t)?.as_deref() != prior {
        return Err(CHANGED.into());
    }
    if prior.is_some() {
        file.persist(&t.path)
    } else {
        file.persist_noclobber(&t.path)
    }
    .map_err(|_| OUT)?;
    Ok(())
}
fn hash(t: &Target, s: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{}\0{}", t.path.display(), s))
    )
}
pub fn commit(
    c: &Connection,
    call: i64,
    t: &Target,
    old: Option<&str>,
    text: &str,
) -> Result<(), String> {
    replace(t, old, text)?;
    c.execute(
        "UPDATE tool_calls SET status='done',backup=?,digest=?,finished=? WHERE id=?",
        params![old, hash(t, text), db::now(), call],
    )
    .map_err(|_| DB_ERR)?;
    crate::media::copy_document(c, call, text)?;
    Ok(())
}
pub fn review(c: &Connection, call: i64, decision: &str) -> Result<(), String> {
    if decision == "undo" {
        let (agent,name,old,digest):(i64,String,Option<String>,String)=c.query_row("SELECT agent,target,backup,digest FROM tool_calls WHERE id=? AND status='done' AND digest IS NOT NULL",[call],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|CHANGED)?;
        let a = crate::agents::get(c, agent)?;
        let t = resolve(&a, &name, true)?;
        let current = read(&t)?;
        if hash(&t, &current) != digest {
            return Err(CHANGED.into());
        }
        c.execute("UPDATE tool_calls SET status='unknown' WHERE id=?", [call])
            .map_err(|_| DB_ERR)?;
        if let Some(prior) = old {
            replace(&t, Some(&current), &prior)?
        } else {
            fs::remove_file(t.path).map_err(|_| OUT)?
        }
    } else if !matches!(decision, "completed" | "retry" | "abort") {
        return Err("Invalid review decision.".into());
    }
    let n=c.execute("UPDATE tool_calls SET status=?,backup=NULL,digest=NULL,finished=? WHERE id=? AND status='unknown'",params![decision,db::now(),call]).map_err(|_|DB_ERR)?;
    if n != 1 {
        return Err("No pending action.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_escape_and_require_a_matching_undo() {
        let c = db::open(Path::new(":memory:")).unwrap();
        let root = tempfile::tempdir().unwrap();
        c.execute(
            "UPDATE agents SET workspace_path=? WHERE id=1",
            [folder(root.path()).unwrap()],
        )
        .unwrap();
        let a = crate::agents::get(&c, 1).unwrap();
        for name in [
            "../proof.txt",
            r"C:\proof.txt",
            "NUL.txt",
            "README.md:proof.txt",
            ".env.txt",
            "file.exe",
        ] {
            assert!(resolve(&a, name, true).is_err())
        }
        let t = resolve(&a, "proof.txt", true).unwrap();
        c.execute(
            "INSERT INTO tool_calls(id,agent,target,status) VALUES(1,1,'proof.txt','started')",
            [],
        )
        .unwrap();
        commit(&c, 1, &t, None, "new text").unwrap();
        fs::write(&t.path, "human edit").unwrap();
        assert!(review(&c, 1, "undo").is_err());
        assert_eq!(read(&t).unwrap(), "human edit");
        fs::write(&t.path, "new text").unwrap();
        review(&c, 1, "undo").unwrap();
        assert!(!t.path.exists())
    }
    #[test]
    fn windows_junction() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let link = root.path().join("escaped");
        let ok = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(outside.path())
            .output()
            .unwrap();
        assert!(ok.status.success());
        let mut a = crate::agents::get(&db::open(Path::new(":memory:")).unwrap(), 1).unwrap();
        a.workspace = Some(folder(root.path()).unwrap());
        assert!(resolve(&a, "escaped/proof.txt", true).is_err());
        assert!(resolve(&a, "escaped/proof.txt", false).is_err());
    }
}
