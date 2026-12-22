use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("That doesn't look like a link: {0}")]
    BadUrl(String),
    #[error("Network problem: {0}")]
    Http(String),
    #[error("The video is too large to process on this device")]
    TooLarge,
    #[error("Couldn't read the audio: {0}")]
    Audio(String),
    #[error("Speech recognition failed: {0}")]
    Transcribe(String),
    #[error("Speech recognition isn't available in this build")]
    TranscribeUnavailable,
    #[error("The speech model isn't downloaded yet")]
    ModelMissing,
    #[error("{0}")]
    Other(String),
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Error::Http("the request timed out".into())
        } else if e.is_connect() {
            Error::Http("couldn't connect — check your internet connection".into())
        } else {
            Error::Http(e.without_url().to_string())
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.to_string())
    }
}
