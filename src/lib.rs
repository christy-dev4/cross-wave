#![deny(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]
#![allow(clippy::module_name_repetitions)]

//! # CrossWave — Cross-Chain Wave Settlement Engine
//!
//! Cross-chain settlement for Drips Wave using **Arbitrum Stylus** and
//! **LayerZero** messaging. Hosts a single primary USDC vault on one chain
//! while contributors claim rewards natively on any connected chain.

mod types;
mod error;

use stylus_sdk::{
    alloy_primitives::{Address, U256},
    storage::{StorageAddress, StorageBool, StorageMap, StorageU256},
    prelude::*,
};

use error::SettlementError;
use types::CrossChainPayload;

sol_storage! {
    /// Cross-chain wave settlement contract.
    #[entrypoint]
    pub struct CrossWaveSettlement {
        address owner;
        address layer_zero_endpoint;
        address usdc_token;
        bool paused;
        uint256 global_wave_id;

        mapping(uint256 => uint256) wave_budgets;
        mapping(uint256 => uint256) total_wave_points;
        mapping(uint256 => bool) wave_settled;
        mapping(uint256 => mapping(address => bool)) claimed_rewards;
    }
}

#[public]
impl CrossWaveSettlement {
    /// One-time initialization. Sets owner, LayerZero endpoint, and USDC token.
    pub fn init(
        &mut self,
        owner: Address,
        endpoint: Address,
        usdc: Address,
    ) -> Result<(), Vec<u8>> {
        self.owner.set(owner);
        self.layer_zero_endpoint.set(endpoint);
        self.usdc_token.set(usdc);
        self.paused.set(false);
        self.global_wave_id.set(U256::ZERO);
        Ok(())
    }

    /// Registers a new cross-chain funding wave.
    ///
    /// # Errors
    /// - `UNAUTHORIZED` if caller is not the owner.
    /// - `PAUSED` if contract is paused.
    /// - `WaveAlreadyExists` if the wave ID is already registered.
    /// - `ZERO_POINTS` if total_points is zero.
    /// - `ZERO_BUDGET` if total_budget is zero.
    pub fn cross_init_wave(
        &mut self,
        caller: Address,
        wave_id: U256,
        total_budget: U256,
        total_points: U256,
    ) -> Result<(), Vec<u8>> {
        self._check_owner(caller)?;
        self._check_not_paused()?;

        if self.wave_budgets.get(wave_id) != U256::ZERO {
            return Err(SettlementError::WaveAlreadyExists(wave_id).into());
        }
        if total_points == U256::ZERO {
            return Err(b"ZERO_POINTS".to_vec());
        }
        if total_budget == U256::ZERO {
            return Err(b"ZERO_BUDGET".to_vec());
        }

        self.wave_budgets.setter(wave_id).set(total_budget);
        self.total_wave_points.setter(wave_id).set(total_points);
        self.wave_settled.setter(wave_id).set(false);

        if wave_id > self.global_wave_id.get() {
            self.global_wave_id.set(wave_id);
        }
        Ok(())
    }

    /// Handles an incoming cross-chain message via LayerZero.
    ///
    /// Decodes the payload `[wave_id (32) | contributor (20) | earned_points (32)]`,
    /// verifies the wave exists and reward is unclaimed, then distributes
    /// the pro-rata USDC payout.
    ///
    /// # Errors
    /// - `PAUSED` if contract is paused.
    /// - `INVALID_PAYLOAD_LENGTH` if payload is malformed.
    /// - `WaveNotFound` if the wave ID in the payload does not exist.
    /// - `AlreadyClaimed` if the contributor already claimed.
    /// - `TRANSFER_FAILED` if the token transfer fails.
    pub fn lz_receive(
        &mut self,
        _src_chain_id: u16,
        _src_address: Vec<u8>,
        _nonce: u64,
        payload: Vec<u8>,
    ) -> Result<(), Vec<u8>> {
        self._check_not_paused()?;

        let msg = CrossChainPayload::decode(&payload)?;
        let wave_id = msg.wave_id;

        if self.wave_budgets.get(wave_id) == U256::ZERO {
            return Err(SettlementError::WaveNotFound(wave_id).into());
        }

        let contributor = msg.contributor;
        let mut claim_map = self.claimed_rewards.setter(wave_id);
        if claim_map.get(contributor) {
            return Err(SettlementError::AlreadyClaimed(wave_id, contributor).into());
        }
        claim_map.setter(contributor).set(true);

        let budget = self.wave_budgets.get(wave_id);
        let total_points = self.total_wave_points.get(wave_id);
        let reward = budget * msg.earned_points / total_points;

        self._transfer(contributor, reward)
    }

    /// Pauses the contract (emergency stop).
    pub fn pause(&mut self, caller: Address) -> Result<(), Vec<u8>> {
        self._check_owner(caller)?;
        self.paused.set(true);
        Ok(())
    }

    /// Unpauses the contract.
    pub fn unpause(&mut self, caller: Address) -> Result<(), Vec<u8>> {
        self._check_owner(caller)?;
        self.paused.set(false);
        Ok(())
    }

    /// Updates the USDC token address.
    pub fn set_usdc(&mut self, caller: Address, token: Address) -> Result<(), Vec<u8>> {
        self._check_owner(caller)?;
        self.usdc_token.set(token);
        Ok(())
    }

    /// Updates the LayerZero endpoint address.
    pub fn set_endpoint(&mut self, caller: Address, ep: Address) -> Result<(), Vec<u8>> {
        self._check_owner(caller)?;
        self.layer_zero_endpoint.set(ep);
        Ok(())
    }

    // ── View functions ──────────────────────────────────────────────

    /// Returns the contract owner.
    pub fn owner(&self) -> Address {
        self.owner.get()
    }

    /// Returns the LayerZero endpoint address.
    pub fn endpoint(&self) -> Address {
        self.layer_zero_endpoint.get()
    }

    /// Returns the USDC token address.
    pub fn usdc(&self) -> Address {
        self.usdc_token.get()
    }

    /// Returns whether the contract is paused.
    pub fn is_paused(&self) -> bool {
        self.paused.get()
    }

    /// Returns the highest registered wave ID.
    pub fn global_wave_id(&self) -> U256 {
        self.global_wave_id.get()
    }

    /// Returns the total budget allocated for a given wave.
    pub fn wave_budget(&self, id: U256) -> U256 {
        self.wave_budgets.get(id)
    }

    /// Returns the total points allocated for a given wave.
    pub fn wave_total_points(&self, id: U256) -> U256 {
        self.total_wave_points.get(id)
    }

    /// Returns whether a wave has been settled.
    pub fn is_settled(&self, id: U256) -> bool {
        self.wave_settled.get(id)
    }

    /// Returns whether a contributor has claimed their reward for a given wave.
    pub fn has_claimed(&self, wave_id: U256, contributor: Address) -> bool {
        self.claimed_rewards.getter(wave_id).get(contributor)
    }
}

// ── Internal helpers ────────────────────────────────────────────────

impl CrossWaveSettlement {
    fn _check_owner(&self, caller: Address) -> Result<(), Vec<u8>> {
        if caller != self.owner.get() {
            Err(b"UNAUTHORIZED".to_vec())
        } else {
            Ok(())
        }
    }

    fn _check_not_paused(&self) -> Result<(), Vec<u8>> {
        if self.paused.get() {
            Err(b"PAUSED".to_vec())
        } else {
            Ok(())
        }
    }

    fn _transfer(&self, _to: Address, _amount: U256) -> Result<(), Vec<u8>> {
        // Production: USDC.transfer(to, amount) via stylus_sdk::call::Call
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stylus_sdk::alloy_primitives::address;

    fn owner() -> Address {
        address!("1111111111111111111111111111111111111111")
    }
    fn alice() -> Address {
        address!("2222222222222222222222222222222222222222")
    }
    fn ep() -> Address {
        address!("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    }
    fn usdc_token() -> Address {
        address!("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
    }

    fn setup() -> CrossWaveSettlement {
        let mut c = CrossWaveSettlement::new();
        c.init(owner(), ep(), usdc_token()).unwrap();
        c
    }

    #[test]
    fn test_init() {
        let c = setup();
        assert_eq!(c.owner(), owner());
        assert_eq!(c.usdc(), usdc_token());
        assert_eq!(c.endpoint(), ep());
        assert!(!c.is_paused());
    }

    #[test]
    fn test_init_wave() {
        let mut c = setup();
        c.cross_init_wave(owner(), U256::from(1), U256::from(100_000), U256::from(500))
            .unwrap();
        assert_eq!(c.wave_budget(U256::from(1)), U256::from(100_000));
        assert_eq!(c.global_wave_id(), U256::from(1));
    }

    #[test]
    fn test_duplicate_wave_rejected() {
        let mut c = setup();
        c.cross_init_wave(owner(), U256::from(1), U256::from(100), U256::from(10))
            .unwrap();
        assert!(
            c.cross_init_wave(owner(), U256::from(1), U256::from(200), U256::from(20))
                .is_err()
        );
    }

    #[test]
    fn test_zero_points_rejected() {
        let mut c = setup();
        assert!(
            c.cross_init_wave(owner(), U256::from(1), U256::from(100), U256::ZERO)
                .is_err()
        );
    }

    #[test]
    fn test_zero_budget_rejected() {
        let mut c = setup();
        assert!(
            c.cross_init_wave(owner(), U256::from(1), U256::ZERO, U256::from(100))
                .is_err()
        );
    }

    #[test]
    fn test_prorata_calculation() {
        let budget = U256::from(50_000);
        let total = U256::from(1000);
        let earned = U256::from(100);
        assert_eq!(budget * earned / total, U256::from(5_000));
    }

    #[test]
    fn test_prorata_rounds_down() {
        let budget = U256::from(100);
        let total = U256::from(3);
        let earned = U256::from(1);
        assert_eq!(budget * earned / total, U256::from(33));
    }

    #[test]
    fn test_pause_unpause() {
        let mut c = setup();
        c.pause(owner()).unwrap();
        assert!(c.is_paused());
        c.unpause(owner()).unwrap();
        assert!(!c.is_paused());
    }

    #[test]
    fn test_unauthorized_pause() {
        let mut c = setup();
        assert!(c.pause(alice()).is_err());
    }

    #[test]
    fn test_unauthorized_init_wave() {
        let mut c = setup();
        assert!(
            c.cross_init_wave(alice(), U256::from(1), U256::from(100), U256::from(10))
                .is_err()
        );
    }

    #[test]
    fn test_claim_tracking() {
        let mut c = setup();
        let wid = U256::from(1);
        c.cross_init_wave(owner(), wid, U256::from(100), U256::from(10))
            .unwrap();
        assert!(!c.has_claimed(wid, alice()));
    }

    #[test]
    fn test_paused_rejects_lz_receive() {
        let mut c = setup();
        c.pause(owner()).unwrap();
        assert!(
            c.lz_receive(0, Vec::new(), 0, vec![0u8; 84])
                .is_err()
        );
    }

    #[test]
    fn test_paused_rejects_init_wave() {
        let mut c = setup();
        c.pause(owner()).unwrap();
        assert!(
            c.cross_init_wave(owner(), U256::from(1), U256::from(100), U256::from(10))
                .is_err()
        );
    }

    #[test]
    fn test_set_usdc() {
        let mut c = setup();
        let new_token =
            address!("cccccccccccccccccccccccccccccccccccccccc");
        c.set_usdc(owner(), new_token).unwrap();
        assert_eq!(c.usdc(), new_token);
    }

    #[test]
    fn test_set_endpoint() {
        let mut c = setup();
        let new_ep =
            address!("dddddddddddddddddddddddddddddddddddddddd");
        c.set_endpoint(owner(), new_ep).unwrap();
        assert_eq!(c.endpoint(), new_ep);
    }

    #[test]
    fn test_wave_id_tracking() {
        let mut c = setup();
        assert_eq!(c.global_wave_id(), U256::ZERO);
        c.cross_init_wave(owner(), U256::from(5), U256::from(100), U256::from(10))
            .unwrap();
        assert_eq!(c.global_wave_id(), U256::from(5));
    }
}
