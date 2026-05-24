#!/usr/bin/env bash
# Variable-supply token: authority can mint new tokens and rotate control.
# Demonstrates authority rotation to a new admin who continues minting.
set -euo pipefail

WALLET=${WALLET_BIN:-./target/release/wallet}

echo "=== Variable-Supply Token Example ==="

# Step 1: Create token with authority
echo "[1/5] Creating token 'VARIABLE' with initial supply 1,000..."
$WALLET token new-with-authority \
  --definition-account-id "$DEF_ACCOUNT" \
  --supply-account-id "$SUPPLY_ACCOUNT" \
  --name "VARIABLE" \
  --initial-supply 1000 \
  --authority "$AUTHORITY_ACCOUNT"

# Step 2: Mint additional supply
echo "[2/5] Authority mints 500 tokens..."
$WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 500 \
  --authority-signer "$AUTHORITY_ACCOUNT"

# Step 3: Rotate authority to new admin
echo "[3/5] Rotating authority to new admin..."
$WALLET token rotate-authority \
  --definition "$DEF_ACCOUNT" \
  --new-authority "$NEW_AUTHORITY_ACCOUNT" \
  --authority-signer "$AUTHORITY_ACCOUNT"

# Step 4: New admin mints more tokens
echo "[4/5] New authority mints 300 tokens..."
$WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 300 \
  --authority-signer "$NEW_AUTHORITY_ACCOUNT"

# Step 5: Verify old admin can no longer mint
echo "[5/5] Old authority attempts mint (should fail)..."
if $WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 100 \
  --authority-signer "$AUTHORITY_ACCOUNT" 2>/dev/null; then
  echo "ERROR: Old authority should have been rejected!"
  exit 1
else
  echo "OK: Old authority correctly rejected after rotation."
fi

echo "=== Variable-Supply Token Example Complete ==="
echo "Final state: total_supply = 1,800 (1,000 initial + 500 + 300)"
