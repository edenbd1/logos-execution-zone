#!/usr/bin/env bash
# LP-0013 end-to-end demo: Token Authority Lifecycle
# Runs against a standalone LEZ sequencer with RISC0_DEV_MODE=0 (real STARK proofs).
#
# Lifecycle: create token with authority -> mint -> rotate -> mint with new admin
#            -> revoke -> verify mint rejected
set -euo pipefail

export RISC0_DEV_MODE=${RISC0_DEV_MODE:-0}

echo "============================================"
echo "  LP-0013: Token Authority Lifecycle Demo"
echo "  RISC0_DEV_MODE=$RISC0_DEV_MODE"
echo "============================================"
echo ""

# --- Build ---
echo "[build] Building wallet and programs in release mode..."
cargo build --release -p wallet 2>&1 | tail -3
WALLET=./target/release/wallet

# --- Start sequencer ---
echo ""
echo "[infra] Starting standalone LEZ sequencer via docker-compose..."
docker compose up -d --wait 2>&1 | tail -5
sleep 5

cleanup() {
  echo ""
  echo "[cleanup] Stopping sequencer..."
  docker compose down 2>/dev/null || true
}
trap cleanup EXIT

# --- Init wallet ---
echo ""
echo "[wallet] Initializing wallet..."
$WALLET init --force 2>&1 | tail -3

# --- Deploy updated token program ---
echo ""
echo "[deploy] Deploying updated token program with authority support..."
DEPLOY_TX=$($WALLET deploy-program --program-elf target/release/token 2>&1 | tail -1)
echo "  Deploy tx: $DEPLOY_TX"

# --- Generate accounts ---
echo ""
echo "[accounts] Generating accounts..."
DEF_ACCOUNT=$($WALLET generate-account 2>&1 | grep -oE '[A-Za-z0-9]{32,}' | head -1)
SUPPLY_ACCOUNT=$($WALLET generate-account 2>&1 | grep -oE '[A-Za-z0-9]{32,}' | head -1)
HOLDER_ACCOUNT=$($WALLET generate-account 2>&1 | grep -oE '[A-Za-z0-9]{32,}' | head -1)
NEW_ADMIN_ACCOUNT=$($WALLET generate-account 2>&1 | grep -oE '[A-Za-z0-9]{32,}' | head -1)

echo "  Definition:   $DEF_ACCOUNT"
echo "  Supply:       $SUPPLY_ACCOUNT"
echo "  Holder:       $HOLDER_ACCOUNT"
echo "  New Admin:    $NEW_ADMIN_ACCOUNT"

# --- Step 1: Create token with authority ---
echo ""
echo "[1/6] Creating token 'DEMO' with initial supply 1000, authority = $DEF_ACCOUNT..."
TX1=$($WALLET token new-with-authority \
  --definition-account-id "$DEF_ACCOUNT" \
  --supply-account-id "$SUPPLY_ACCOUNT" \
  --name "DEMO" \
  --initial-supply 1000 \
  --authority "$DEF_ACCOUNT" 2>&1 | tail -1)
echo "  Tx: $TX1"

# --- Step 2: Mint with authority ---
echo ""
echo "[2/6] Minting 500 tokens to holder..."
TX2=$($WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 500 \
  --authority-signer "$DEF_ACCOUNT" 2>&1 | tail -1)
echo "  Tx: $TX2"

# --- Step 3: Rotate authority ---
echo ""
echo "[3/6] Rotating authority from $DEF_ACCOUNT to $NEW_ADMIN_ACCOUNT..."
TX3=$($WALLET token rotate-authority \
  --definition "$DEF_ACCOUNT" \
  --new-authority "$NEW_ADMIN_ACCOUNT" \
  --authority-signer "$DEF_ACCOUNT" 2>&1 | tail -1)
echo "  Tx: $TX3"

# --- Step 4: New admin mints ---
echo ""
echo "[4/6] New admin mints 300 tokens..."
TX4=$($WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 300 \
  --authority-signer "$NEW_ADMIN_ACCOUNT" 2>&1 | tail -1)
echo "  Tx: $TX4"

# --- Step 5: Revoke authority ---
echo ""
echo "[5/6] Revoking authority (supply becomes permanently fixed)..."
TX5=$($WALLET token revoke-authority \
  --definition "$DEF_ACCOUNT" \
  --authority-signer "$NEW_ADMIN_ACCOUNT" 2>&1 | tail -1)
echo "  Tx: $TX5"

# --- Step 6: Verify mint fails after revocation ---
echo ""
echo "[6/6] Attempting mint after revocation (should fail)..."
if $WALLET token mint-with-authority \
  --definition "$DEF_ACCOUNT" \
  --holder "$HOLDER_ACCOUNT" \
  --amount 100 \
  --authority-signer "$NEW_ADMIN_ACCOUNT" 2>/dev/null; then
  echo "  ERROR: Mint should have been rejected!"
  exit 1
else
  echo "  OK: Mint correctly rejected — authority permanently revoked."
fi

echo ""
echo "============================================"
echo "  Demo Complete"
echo "  Final state: supply = 1800 (1000 + 500 + 300)"
echo "  Authority: REVOKED (permanent)"
echo "  RISC0_DEV_MODE=$RISC0_DEV_MODE"
echo "============================================"
echo ""
echo "Transaction hashes:"
echo "  [1] NewFungibleDefinitionWithAuthority: $TX1"
echo "  [2] MintWithAuthority:                  $TX2"
echo "  [3] RotateAuthority:                    $TX3"
echo "  [4] MintWithAuthority (new admin):      $TX4"
echo "  [5] RevokeAuthority:                    $TX5"
echo "  [6] MintWithAuthority (rejected):       REJECTED"
