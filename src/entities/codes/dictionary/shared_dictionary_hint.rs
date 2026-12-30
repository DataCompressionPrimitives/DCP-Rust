use crate::entities::integrity::Sha256;
use crate::{DcpError, Result};

/// Immutable hint for RFC 9842 shared-dictionary codecs.
///
/// Holds a defensive copy of the raw external dictionary, the logical content length, and the
/// dictionary's SHA-256 digest used to validate `dcb`/`dcz` headers. Instances are immutable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedDictionaryHint {
    dictionary: Vec<u8>,
    digest: Vec<u8>,
    content_length: i64,
}

impl SharedDictionaryHint {
    pub fn new<D: AsRef<[u8]>>(dictionary: D, content_length: i64) -> Result<Self> {
        if content_length < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Content length must be non-negative: {content_length}"
            )));
        }
        let dictionary = dictionary.as_ref().to_vec();
        let digest = Sha256::digest(&dictionary);
        Ok(Self {
            dictionary,
            digest,
            content_length,
        })
    }

    pub fn dictionary(&self) -> Vec<u8> {
        self.dictionary.clone()
    }

    pub fn content_length(&self) -> i64 {
        self.content_length
    }

    pub fn digest(&self) -> Vec<u8> {
        self.digest.clone()
    }

    pub(crate) fn total_length(&self) -> Result<i64> {
        (self.dictionary.len() as i64)
            .checked_add(self.content_length)
            .ok_or_else(|| {
                DcpError::invalid_argument("Shared-dictionary total length out of range.")
            })
    }

    pub(crate) fn dictionary_internal(&self) -> &[u8] {
        &self.dictionary
    }

    pub(crate) fn digest_internal(&self) -> &[u8] {
        &self.digest
    }
}
