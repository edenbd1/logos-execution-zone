#![expect(
    clippy::shadow_unrelated,
    clippy::tests_outside_test_module,
    reason = "We don't care about these in tests"
)]

use std::time::Duration;

use anyhow::{Context as _, Result};
use integration_tests::{TIME_TO_WAIT_FOR_BLOCK_SECONDS, TestContext};
use log::info;
use nssa::AccountId;
use sequencer_service_rpc::RpcClient as _;
use token_core::TokenDefinition;
use tokio::test;
use wallet::cli::{
    Command, SubcommandReturnValue,
    account::{AccountSubcommand, NewSubcommand},
    programs::token::TokenProgramAgnosticSubcommand,
};

async fn create_public_account(ctx: &mut TestContext) -> Result<AccountId> {
    let result = wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Account(AccountSubcommand::New(NewSubcommand::Public {
            cci: None,
            label: None,
        })),
    )
    .await?;
    match result {
        SubcommandReturnValue::RegisterAccount { account_id } => Ok(account_id),
        _ => anyhow::bail!("Expected RegisterAccount return value"),
    }
}

#[test]
async fn create_token_with_authority_and_mint() -> Result<()> {
    let mut ctx = TestContext::new().await?;

    let definition_id = create_public_account(&mut ctx).await?;
    let supply_id = create_public_account(&mut ctx).await?;
    let holder_id = create_public_account(&mut ctx).await?;

    info!("Creating token with authority...");
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::NewWithAuthority {
            definition_account_id: definition_id,
            supply_account_id: supply_id,
            name: "AUTH_TEST".to_owned(),
            initial_supply: 1000,
            authority: definition_id,
        }),
    )
    .await
    .context("NewFungibleDefinitionWithAuthority failed")?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    info!("Minting with authority...");
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 500,
            authority_signer: definition_id,
        }),
    )
    .await
    .context("MintWithAuthority failed")?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    let account = ctx
        .wallet()
        .sequencer_client
        .get_account(definition_id)
        .await?;
    let def = TokenDefinition::try_from(&account.data)?;
    match def {
        TokenDefinition::FungibleWithAuthority { total_supply, .. } => {
            assert_eq!(total_supply, 1500, "Total supply should be 1000 + 500");
        }
        _ => anyhow::bail!("Expected FungibleWithAuthority definition"),
    }

    info!("create_token_with_authority_and_mint: PASSED");
    Ok(())
}

#[test]
async fn rotate_then_mint_succeeds() -> Result<()> {
    let mut ctx = TestContext::new().await?;

    let definition_id = create_public_account(&mut ctx).await?;
    let supply_id = create_public_account(&mut ctx).await?;
    let holder_id = create_public_account(&mut ctx).await?;
    let new_admin_id = create_public_account(&mut ctx).await?;

    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::NewWithAuthority {
            definition_account_id: definition_id,
            supply_account_id: supply_id,
            name: "ROTATE_TEST".to_owned(),
            initial_supply: 1000,
            authority: definition_id,
        }),
    )
    .await?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    info!("Rotating authority...");
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::RotateAuthority {
            definition: definition_id,
            new_authority: new_admin_id,
            authority_signer: definition_id,
        }),
    )
    .await
    .context("RotateAuthority failed")?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    info!("New admin minting...");
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 200,
            authority_signer: new_admin_id,
        }),
    )
    .await
    .context("MintWithAuthority with new admin failed")?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    let account = ctx
        .wallet()
        .sequencer_client
        .get_account(definition_id)
        .await?;
    let def = TokenDefinition::try_from(&account.data)?;
    match def {
        TokenDefinition::FungibleWithAuthority {
            total_supply,
            authority,
            ..
        } => {
            assert_eq!(total_supply, 1200);
            assert_eq!(authority.admin(), Some(new_admin_id));
        }
        _ => anyhow::bail!("Expected FungibleWithAuthority"),
    }

    info!("rotate_then_mint_succeeds: PASSED");
    Ok(())
}

#[test]
async fn revoke_then_mint_rejected() -> Result<()> {
    let mut ctx = TestContext::new().await?;

    let definition_id = create_public_account(&mut ctx).await?;
    let supply_id = create_public_account(&mut ctx).await?;
    let holder_id = create_public_account(&mut ctx).await?;

    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::NewWithAuthority {
            definition_account_id: definition_id,
            supply_account_id: supply_id,
            name: "REVOKE_TEST".to_owned(),
            initial_supply: 1000,
            authority: definition_id,
        }),
    )
    .await?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    info!("Revoking authority...");
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::RevokeAuthority {
            definition: definition_id,
            authority_signer: definition_id,
        }),
    )
    .await
    .context("RevokeAuthority failed")?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    let account = ctx
        .wallet()
        .sequencer_client
        .get_account(definition_id)
        .await?;
    let def = TokenDefinition::try_from(&account.data)?;
    match def {
        TokenDefinition::FungibleWithAuthority { authority, .. } => {
            assert!(authority.is_renounced(), "Authority should be renounced");
        }
        _ => anyhow::bail!("Expected FungibleWithAuthority"),
    }

    info!("Attempting mint after revocation (should fail)...");
    let result = wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 100,
            authority_signer: definition_id,
        }),
    )
    .await;

    assert!(result.is_err(), "Mint after revoke should fail");

    info!("revoke_then_mint_rejected: PASSED");
    Ok(())
}

#[test]
async fn wrong_signer_mint_rejected() -> Result<()> {
    let mut ctx = TestContext::new().await?;

    let definition_id = create_public_account(&mut ctx).await?;
    let supply_id = create_public_account(&mut ctx).await?;
    let holder_id = create_public_account(&mut ctx).await?;
    let wrong_signer = create_public_account(&mut ctx).await?;

    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::NewWithAuthority {
            definition_account_id: definition_id,
            supply_account_id: supply_id,
            name: "WRONG_SIG_TEST".to_owned(),
            initial_supply: 1000,
            authority: definition_id,
        }),
    )
    .await?;

    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    info!("Attempting mint with wrong signer (should fail)...");
    let result = wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 100,
            authority_signer: wrong_signer,
        }),
    )
    .await;

    assert!(result.is_err(), "Mint with wrong signer should fail");

    info!("wrong_signer_mint_rejected: PASSED");
    Ok(())
}

#[test]
async fn full_lifecycle_create_mint_rotate_revoke() -> Result<()> {
    let mut ctx = TestContext::new().await?;

    let definition_id = create_public_account(&mut ctx).await?;
    let supply_id = create_public_account(&mut ctx).await?;
    let holder_id = create_public_account(&mut ctx).await?;
    let new_admin_id = create_public_account(&mut ctx).await?;

    // Create
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::NewWithAuthority {
            definition_account_id: definition_id,
            supply_account_id: supply_id,
            name: "LIFECYCLE".to_owned(),
            initial_supply: 1000,
            authority: definition_id,
        }),
    )
    .await?;
    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    // Mint 500
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 500,
            authority_signer: definition_id,
        }),
    )
    .await?;
    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    // Rotate
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::RotateAuthority {
            definition: definition_id,
            new_authority: new_admin_id,
            authority_signer: definition_id,
        }),
    )
    .await?;
    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    // New admin mints 300
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::MintWithAuthority {
            definition: definition_id,
            holder: holder_id,
            amount: 300,
            authority_signer: new_admin_id,
        }),
    )
    .await?;
    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    // Revoke
    wallet::cli::execute_subcommand(
        ctx.wallet_mut(),
        Command::Token(TokenProgramAgnosticSubcommand::RevokeAuthority {
            definition: definition_id,
            authority_signer: new_admin_id,
        }),
    )
    .await?;
    tokio::time::sleep(Duration::from_secs(TIME_TO_WAIT_FOR_BLOCK_SECONDS)).await;

    // Verify final state
    let account = ctx
        .wallet()
        .sequencer_client
        .get_account(definition_id)
        .await?;
    let def = TokenDefinition::try_from(&account.data)?;
    match def {
        TokenDefinition::FungibleWithAuthority {
            total_supply,
            authority,
            ..
        } => {
            assert_eq!(total_supply, 1800, "Expected 1000 + 500 + 300");
            assert!(authority.is_renounced(), "Authority should be revoked");
        }
        _ => anyhow::bail!("Expected FungibleWithAuthority"),
    }

    info!("full_lifecycle_create_mint_rotate_revoke: PASSED");
    Ok(())
}
