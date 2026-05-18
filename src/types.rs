use stylus_sdk::alloy_primitives::{Address, U256};

/// A decoded cross-chain message payload from LayerZero.
///
/// Wire format: `[wave_id (32) | contributor (20) | earned_points (32)]`
#[derive(Debug, Clone)]
pub struct CrossChainPayload {
    /// The wave this settlement belongs to.
    pub wave_id: U256,
    /// The contributor receiving the payout.
    pub contributor: Address,
    /// Points earned by the contributor in this wave.
    pub earned_points: U256,
}

impl CrossChainPayload {
    /// Minimum valid payload length in bytes.
    pub const ENCODED_LENGTH: usize = 84;

    /// Decodes a payload from raw bytes.
    ///
    /// # Errors
    /// Returns `INVALID_PAYLOAD_LENGTH` if `data` is shorter than 84 bytes.
    pub fn decode(data: &[u8]) -> Result<Self, Vec<u8>> {
        if data.len() < Self::ENCODED_LENGTH {
            return Err(b"INVALID_PAYLOAD_LENGTH".to_vec());
        }
        Ok(Self {
            wave_id: U256::from_be_slice(&data[0..32]),
            contributor: Address::from_slice(&data[32..52]),
            earned_points: U256::from_be_slice(&data[52..84]),
        })
    }

    /// Encodes the payload to raw bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::ENCODED_LENGTH);
        buf.extend_from_slice(&self.wave_id.to_be_bytes::<32>());
        buf.extend_from_slice(self.contributor.as_slice());
        buf.extend_from_slice(&self.earned_points.to_be_bytes::<32>());
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_payload_roundtrip() {
        let original = CrossChainPayload {
            wave_id: U256::from(42),
            contributor: Address::from_slice(&[0xabu8; 20]),
            earned_points: U256::from(100),
        };
        let encoded = original.encode();
        let decoded = CrossChainPayload::decode(&encoded).unwrap();

        assert_eq!(decoded.wave_id, original.wave_id);
        assert_eq!(decoded.contributor, original.contributor);
        assert_eq!(decoded.earned_points, original.earned_points);
    }

    #[test]
    fn test_payload_too_short() {
        assert!(CrossChainPayload::decode(&[0u8; 10]).is_err());
    }

    #[test]
    fn test_payload_exact_length() {
        let data = vec![0u8; 84];
        assert!(CrossChainPayload::decode(&data).is_ok());
    }
}
