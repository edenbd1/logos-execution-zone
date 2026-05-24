# LP-0013: Token Program Improvements — Mint Authority Model

## Overview

This document describes the mint authority model added to the LEZ Token program. The implementation introduces four new instruction variants and a reusable authority library (`lez-approval`) that fulfils [RFP-001](https://github.com/logos-co/rfp/blob/master/RFPs/RFP-001-admin-authority-lib.md).

## Architecture

### Authority State Machine

```
  Authority::new(admin)
         │
         ├── gate(admin)       → OK
         ├── gate(other)       → panic!(Unauthorized)
         ├── rotate(admin, B)  → Authority::new(B)
         └── revoke(admin)     → Authority::renounced()
                                     │
                                     ├── gate(any)     → panic!(Renounced)
                                     ├── rotate(any,_) → panic!(Renounced)
                                     └── revoke(any)   → panic!(Renounced)
```

The `Authority` wrapper enforces three invariants:
1. Only the current admin can call gated operations.
2. Rotation atomically replaces the admin — the old admin is immediately rejected.
3. Revocation is **terminal** — the `None` state cannot be reversed.

### Security Model

Authority is verified **cryptographically** at the account level, not via instruction data. The `authority_signer` is a separate `pre_state` account whose `is_authorized` flag is checked by the runtime. This means the authority public key is never passed as an instruction argument — it is always resolved from a signed account in the transaction's account list, preventing spoofing.

### New Instruction Variants

| Instruction | Accounts | Description |
|---|---|---|
| `NewFungibleDefinitionWithAuthority` | definition (auth), holding (auth) | Creates a `FungibleWithAuthority` token definition with an initial supply and mint authority. |
| `MintWithAuthority` | definition (auth), holding, authority_signer (auth) | Mints tokens gated by the recorded authority. Panics with `Unauthorized` or `Renounced`. |
| `RotateAuthority` | definition (auth), authority_signer (auth) | Replaces the current authority with a new one. Atomic single-field write. |
| `RevokeAuthority` | definition (auth), authority_signer (auth) | Permanently revokes the authority. Sets the admin to `None` (terminal). |

> **Note:** The regular `Mint` instruction is **rejected** on `FungibleWithAuthority` tokens — callers must use `MintWithAuthority` instead. The `Burn` instruction works normally on `FungibleWithAuthority` tokens (any holder can burn their own tokens).

### `FungibleWithAuthority` Variant

A new variant of `TokenDefinition` that extends `Fungible` with an `authority: Authority` field:

```rust
TokenDefinition::FungibleWithAuthority {
    name: String,
    total_supply: u128,
    metadata_id: Option<AccountId>,
    authority: Authority,
}
```

This is a **new enum variant**, not a modification of the existing `Fungible` variant. Pre-existing `Fungible` definitions and all other instruction paths remain fully backward-compatible.

### `lez-approval` Crate (RFP-001)

The `lez-approval/` crate provides:

- `Authority(Option<AccountId>)` — single-admin wrapper with hidden internal state.
- `ApprovalError { Unauthorized, Renounced }` — two-variant error type.
- `gate(signer)` — panics if the signer is not the admin.
- `rotate(signer, new_admin)` — gates, then atomically replaces the admin.
- `revoke(signer)` — gates, then permanently sets admin to `None`.

The crate depends only on `nssa_core::account::AccountId` and is reusable by any LEZ program.

### Error Codes

| Error | Panic Message | When |
|---|---|---|
| `ApprovalError::Unauthorized` | "Unauthorized: signer is not the current authority" | Wrong signer passed to gate/rotate/revoke |
| `ApprovalError::Renounced` | "Renounced: authority has been permanently revoked" | Any operation on a revoked authority |

## CLI Usage

All CLI commands use `CliAccountMention` for account arguments, which supports both raw account IDs and human-readable labels with privacy-preserving display.

### Create token with authority

```bash
wallet token new-with-authority \
  --definition-account-id <DEF_ID> \
  --supply-account-id <SUPPLY_ID> \
  --name "MyToken" \
  --initial-supply 1000000 \
  --authority <AUTHORITY_ACCOUNT_ID>
```

### Mint with authority

```bash
wallet token mint-with-authority \
  --definition <DEF_ID> \
  --holder <HOLDER_ID> \
  --amount 5000 \
  --authority-signer <AUTHORITY_ACCOUNT_ID>
```

### Rotate authority

```bash
wallet token rotate-authority \
  --definition <DEF_ID> \
  --new-authority <NEW_ADMIN_ID> \
  --authority-signer <CURRENT_AUTHORITY_ID>
```

### Revoke authority (permanent)

```bash
wallet token revoke-authority \
  --definition <DEF_ID> \
  --authority-signer <AUTHORITY_ACCOUNT_ID>
```

## Token Patterns

### Fixed-Supply Token
1. `new-with-authority` — create token with initial supply
2. `revoke-authority` — permanently fix the supply

### Variable-Supply Token
1. `new-with-authority` — create token
2. `mint-with-authority` — mint as needed
3. Optionally `rotate-authority` to hand off control

### Governance Handoff
1. `new-with-authority` — create token with multisig authority
2. `rotate-authority` — transfer control to a DAO governance account

## Testing

### Token Program Tests (50 total)
```bash
cargo test -p token_program
```

### Authority Unit Tests (13)
```bash
cargo test -p lez-approval
```

**63 tests total** (13 lez-approval + 50 token_program).

### End-to-End Demo
```bash
RISC0_DEV_MODE=0 ./demo.sh
```

## Alternatives Considered

- **Separate authority PDA**: Rejected — doubles per-tx account count with no concurrency benefit on LEZ.
- **Modifying existing `Mint` instruction**: Rejected — breaking change to the wire format that would invalidate all existing callers.
- **`Result`-returning handlers**: Rejected — LEZ guest convention is panic-on-failure; mixing styles is a maintenance trap.
