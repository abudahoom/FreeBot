pub mod catalog;
pub mod codex;
pub mod gemini;
pub mod http;
pub mod ollama;
pub mod vault;
#[derive(Debug, Default)]
pub struct Answer {
    pub agent: Option<i64>,
    pub text: String,
    pub model: String,
    pub provider: String,
    pub notice: String,
    pub input: Option<i64>,
    pub output: Option<i64>,
}
#[cfg(test)]
impl From<&str> for Answer {
    fn from(text: &str) -> Self {
        Self {
            text: text.into(),
            provider: "gemini".into(),
            model: "gemini-3.5-flash-lite".into(),
            ..Default::default()
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    Rate(u64),
    Quota(Option<i64>),
    Network,
    Auth,
    Unavailable,
    Other(&'static str),
}
impl Failure {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Rate(_) => "Rate limited. Retry later.",
            Self::Quota(_) => "Rate limited. The provider's quota is exhausted.",
            Self::Network => "Connection failed. Your draft was kept.",
            Self::Auth => "Sign in or check your credentials in Providers.",
            Self::Unavailable => {
                "This model is currently unavailable. Choose another in Providers."
            }
            Self::Other(s) => s,
        }
    }
}
