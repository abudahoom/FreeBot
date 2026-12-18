use keyring::{Entry, Error};
use zeroize::Zeroizing;
const UNAVAILABLE: &str = "Windows Credential Manager is unavailable.";
pub fn for_provider(p: &str) -> Result<Entry, String> {
    let name = match p {
        "gemini" => "Gemini",
        "opencode" => "OpenCode",
        "claude" => "Anthropic",
        _ => return Err("Invalid credential type.".into()),
    };
    Entry::new("FreeBot", name).map_err(|_| UNAVAILABLE.into())
}
pub fn read(entry: &Entry) -> Result<Option<Zeroizing<String>>, String> {
    match entry.get_password() {
        Ok(s) => Ok(Some(Zeroizing::new(s))),
        Err(Error::NoEntry) => Ok(None),
        Err(_) => Err(UNAVAILABLE.into()),
    }
}
pub fn save(entry: &Entry, key: &str) -> Result<(), String> {
    if !(16..=256).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Enter a valid API key.".into());
    }
    entry.set_password(key).map_err(|_| UNAVAILABLE.into())
}
pub fn remove(entry: &Entry) -> Result<(), String> {
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err(UNAVAILABLE.into()),
    }
}
