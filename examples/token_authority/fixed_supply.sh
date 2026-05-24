#!/usr/bin/env bash
# Fixed-supply token: mint the total supply, then permanently revoke the authority.
# After revocation, no further minting is possible.
set -euo pipefail

WALLET=${WALLET_BIN:-./target/release/wallet}

echo "=== Fixed-Supply Token Example ==="

# Step 1: Create token with authority
echo "[1/4] Creating token 'FIXED' with initial supply 1,000,000..."
$WALLET token new-with-authority \
  --definition-account-id "$DEF_ACCOUNT" \
  --supply-account-id "$SUPPLY_ACCOUNT" \
  --name "FIXED" \
  --initial-supply 1000000 \
  --authority "$AUTHORITY_ACCOUNT"

echo "[2/4] Minting 500,000 additional tokens..."
$WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 500000 \
  --authority-signer "$AUTHORITY_ACCOUNT"

echo "[3/4] Revoking authority (supply becomes permanently fixed at 1,500,000)..."
$WALLET token revoke-authority \
  --definition "$DEF_ACCOUNT" \
  --authority-signer "$AUTHORITY_ACCOUNT"

echo "[4/4] Attempting mint after revocation (should fail)..."
if $WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 100 \
  --authority-signer "$AUTHORITY_ACCOUNT" 2>/dev/null; then
  echo "ERROR: Mint should have failed after revocation!"
  exit 1
else
  echo "OK: Mint correctly rejected after authority revocation."
fi

echo "=== Fixed-Supply Token Example Complete ==="
