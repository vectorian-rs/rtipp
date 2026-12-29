// Name representation from the isolated 266474f experiment.
const INLINE_BYTES: usize = 22;

pub enum ProcessName {
    Inline { bytes: [u8; INLINE_BYTES], len: u8 },
    Long(Box<str>),
}

impl Default for ProcessName {
    fn default() -> Self {
        "".into()
    }
}

impl From<&str> for ProcessName {
    fn from(name: &str) -> Self {
        let mut bytes = [0; INLINE_BYTES];
        if name.len() > bytes.len() {
            return Self::Long(name.into());
        }
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Self::Inline {
            bytes,
            len: name.len() as u8,
        }
    }
}

impl ProcessName {
    fn from_raw(raw: &[u8]) -> Self {
        match String::from_utf8_lossy(raw) {
            std::borrow::Cow::Owned(s) if s.len() > INLINE_BYTES => Self::Long(s.into_boxed_str()),
            name => name.as_ref().into(),
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Inline { bytes, len } => &bytes[..*len as usize],
            Self::Long(name) => name.as_bytes(),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Inline { .. } => std::str::from_utf8(self.as_bytes()).unwrap(),
            Self::Long(name) => name,
        }
    }
}
