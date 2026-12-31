use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("No scan has finished yet")]
    NoScan,
    #[error("That scan is no longer kept")]
    NotKept,
    #[error("Item {0} is not part of the current scan")]
    NotFound(u32),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Msg(String),
}

// The window only shows the message, so the error crosses the bridge as a plain string.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
