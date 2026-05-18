use stylus_sdk::alloy_primitives::{Address, U256};
use std::fmt;

/// Errors that can occur during CrossWave settlement operations.
#[derive(Debug, Clone)]
pub enum SettlementError {
    /// Caller is not the contract owner.
    Unauthorized(Address),
    /// The specified wave ID does not exist.
    WaveNotFound(U256),
    /// The wave ID has already been initialized.
    WaveAlreadyExists(U256),
    /// The contributor has already claimed their reward for this wave.
    AlreadyClaimed(U256, Address),
}

impl fmt::Display for SettlementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized(a) => write!(f, "unauthorized caller: {:?}", a),
            Self::WaveNotFound(id) => write!(f, "wave {} not found", id),
            Self::WaveAlreadyExists(id) => write!(f, "wave {} already exists", id),
            Self::AlreadyClaimed(id, a) => {
                write!(f, "wave {} already claimed by {:?}", id, a)
            }
        }
    }
}

impl From<SettlementError> for Vec<u8> {
    fn from(e: SettlementError) -> Vec<u8> {
        e.to_string().into_bytes()
    }
}
