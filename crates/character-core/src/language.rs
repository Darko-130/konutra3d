//! Languages of the user interface.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::German];

    /// The language's own name, for the language switch.
    pub fn name(self) -> &'static str {
        self.pick("English", "Deutsch")
    }

    /// ISO 639-1 code, used in the settings.
    pub fn code(self) -> &'static str {
        self.pick("en", "de")
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// Both texts stand side by side in the code, so none can be missing.
    pub fn pick<'a>(self, english: &'a str, german: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::German => german,
        }
    }
}
