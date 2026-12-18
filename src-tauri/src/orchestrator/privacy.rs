pub const PAUSE: &str = "Paused: no private-safe provider";
/// No configured route is approved for private content, including fallback.
pub fn allow_cloud(private: bool) -> Result<(), String> {
    if private {
        Err(PAUSE.into())
    } else {
        Ok(())
    }
}
