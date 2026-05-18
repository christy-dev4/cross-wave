# CrossWave — Cross-Chain Wave Settlement Engine

Cross-chain settlement for Drips Wave using **Arbitrum Stylus** and **LayerZero**.

## Problem

Drips Wave coordinates sprints on GitHub, but ecosystems exist on different chains. CrossWave lets an ecosystem host a single primary USDC vault on one chain while contributors claim rewards natively on any connected chain.

## Architecture

- **Global Escrow Vault** — single USDC pool on the primary chain
- **LayerZero Messaging** — verified cross-chain "Wave Completion" payloads
- **Arbitrum Stylus** — Rust compiled to WASM for ultra-low execution fees

## Payload Format

```
[wave_id (32 bytes) | contributor (20 bytes) | earned_points (32 bytes)]
```

## API

| Method | Description | Auth |
|---|---|---|
| `init(owner, endpoint, usdc)` | One-time setup | — |
| `cross_init_wave(caller, wave_id, budget, points)` | Register a funding wave | owner |
| `lz_receive(chain_id, src, nonce, payload)` | Incoming cross-chain claim | LayerZero |
| `pause(caller)` / `unpause(caller)` | Emergency stop | owner |
| `set_usdc(caller, token)` / `set_endpoint(caller, ep)` | Update config | owner |

View functions: `owner()`, `endpoint()`, `usdc()`, `is_paused()`, `global_wave_id()`, `wave_budget(id)`, `wave_total_points(id)`, `is_settled(id)`, `has_claimed(wave_id, addr)`

## Production Tooling

- **CI**: GitHub Actions — format, clippy, native build, WASM build, test, cargo-deny
- **Linting**: `clippy.toml`, `rustfmt.toml`
- **Security**: `deny.toml` for dependency auditing
- **Release**: WASM target with atomics + bulk-memory, LTO, abort-on-panic

## Prerequisites

- [Rust](https://rustup.rs)
- [Arbitrum Stylus toolchain](https://docs.arbitrum.io/stylus/reference/stylus-cli)
- `wasm32-unknown-emscripten` target (`rustup target add wasm32-unknown-emscripten`)

## Quick Start

```bash
cd CrossWave
cargo test                          # run tests
cargo clippy -- -D warnings         # lint
cargo build --release               # native build
cargo build --target wasm32-unknown-emscripten --release  # WASM (Stylus)
```
