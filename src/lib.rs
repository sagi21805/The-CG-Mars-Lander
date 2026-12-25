//! Chooses the linkage of a sentence that is closest to stanza's tree of
//! it.

mod error;
mod linkage;
mod stanza;

pub use error::SentenceError;
pub use linkage::ClosestLinkage;
pub use stanza::{BATCH, PythonError, StanzaError, StanzaServer};
