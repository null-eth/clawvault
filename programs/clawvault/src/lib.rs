use anchor_lang::prelude::*;
use anchor_lang::system_program;

// Deployed devnet program id (Anchor.toml keys list)
declare_id!("n7fcWZ5qYqhxYeEtcE6xa9Ycd8j8K9CizCsy4L4zz8a");

#[program]
pub mod clawvault {
    use super::*;

    /// Create a new SOL vault controlled by `owner`, spendable by `agent`.
    pub fn initialize_vault(
        ctx: Context<InitializeVault>,
        vault_id: u64,
        per_tx_limit_lamports: u64,
        daily_limit_lamports: u64,
    ) -> Result<()> {
        require!(per_tx_limit_lamports > 0, ClawError::InvalidLimit);
        require!(daily_limit_lamports > 0, ClawError::InvalidLimit);

        let cfg = &mut ctx.accounts.vault_config;
        cfg.owner = ctx.accounts.owner.key();
        cfg.agent = ctx.accounts.agent.key();
        cfg.vault_id = vault_id;
        cfg.per_tx_limit_lamports = per_tx_limit_lamports;
        cfg.daily_limit_lamports = daily_limit_lamports;
        cfg.window_start_ts = Clock::get()?.unix_timestamp;
        cfg.spent_in_window_lamports = 0;
        cfg.bump_config = ctx.bumps.vault_config;
        cfg.bump_vault = ctx.bumps.vault;

        Ok(())
    }

    /// Deposit SOL into the vault PDA.
    pub fn deposit_sol(ctx: Context<DepositSol>, amount_lamports: u64) -> Result<()> {
        require!(amount_lamports > 0, ClawError::InvalidAmount);

        let ix = system_program::Transfer {
            from: ctx.accounts.owner.to_account_info(),
            to: ctx.accounts.vault.to_account_info(),
        };
        let cpi_ctx = CpiContext::new(ctx.accounts.system_program.to_account_info(), ix);
        system_program::transfer(cpi_ctx, amount_lamports)?;
        Ok(())
    }

    /// Update limits (owner-only).
    pub fn set_policy(
        ctx: Context<SetPolicy>,
        per_tx_limit_lamports: u64,
        daily_limit_lamports: u64,
    ) -> Result<()> {
        require!(per_tx_limit_lamports > 0, ClawError::InvalidLimit);
        require!(daily_limit_lamports > 0, ClawError::InvalidLimit);

        let cfg = &mut ctx.accounts.vault_config;
        require_keys_eq!(cfg.owner, ctx.accounts.owner.key(), ClawError::Unauthorized);
        cfg.per_tx_limit_lamports = per_tx_limit_lamports;
        cfg.daily_limit_lamports = daily_limit_lamports;
        Ok(())
    }

    /// Spend SOL from the vault PDA to a recipient (agent-only, within limits).
    pub fn spend_sol(ctx: Context<SpendSol>, amount_lamports: u64) -> Result<()> {
        require!(amount_lamports > 0, ClawError::InvalidAmount);

        let cfg = &mut ctx.accounts.vault_config;
        require_keys_eq!(cfg.agent, ctx.accounts.agent.key(), ClawError::Unauthorized);
        require!(amount_lamports <= cfg.per_tx_limit_lamports, ClawError::PerTxLimitExceeded);

        // Rolling daily window: reset after 24h.
        let now = Clock::get()?.unix_timestamp;
        if now.saturating_sub(cfg.window_start_ts) >= 86_400 {
            cfg.window_start_ts = now;
            cfg.spent_in_window_lamports = 0;
        }

        let new_spent = cfg
            .spent_in_window_lamports
            .checked_add(amount_lamports)
            .ok_or(ClawError::MathOverflow)?;
        require!(new_spent <= cfg.daily_limit_lamports, ClawError::DailyLimitExceeded);

        // Transfer lamports from vault PDA to recipient using invoke_signed.
        let cfg_key = cfg.key();
        let bump = cfg.bump_vault;
        let seeds_vault: &[&[u8]] = &[b"vault", cfg_key.as_ref(), &[bump]];
        let signer_seeds: &[&[&[u8]]] = &[seeds_vault];

        let ix = system_program::Transfer {
            from: ctx.accounts.vault.to_account_info(),
            to: ctx.accounts.recipient.to_account_info(),
        };
        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            ix,
            signer_seeds,
        );
        system_program::transfer(cpi_ctx, amount_lamports)?;

        cfg.spent_in_window_lamports = new_spent;
        Ok(())
    }
}

#[account]
pub struct VaultConfig {
    pub owner: Pubkey,
    pub agent: Pubkey,
    pub vault_id: u64,
    pub per_tx_limit_lamports: u64,
    pub daily_limit_lamports: u64,
    pub window_start_ts: i64,
    pub spent_in_window_lamports: u64,
    pub bump_config: u8,
    pub bump_vault: u8,
}

impl VaultConfig {
    pub const SIZE: usize = 32 + 32 + 8 + 8 + 8 + 8 + 8 + 1 + 1;
}

#[derive(Accounts)]
#[instruction(vault_id: u64, per_tx_limit_lamports: u64, daily_limit_lamports: u64)]
pub struct InitializeVault<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    /// The agent authorized to spend from the vault.
    pub agent: SystemAccount<'info>,

    #[account(
        init,
        payer = owner,
        space = 8 + VaultConfig::SIZE,
        seeds = [b"cfg", owner.key().as_ref(), agent.key().as_ref(), &vault_id.to_le_bytes()],
        bump
    )]
    pub vault_config: Account<'info, VaultConfig>,

    /// CHECK: PDA that holds lamports (SOL) and must be a *system-owned* account with **no data**,
    /// otherwise system transfers will fail. We don't read any data from it.
    #[account(
        init,
        payer = owner,
        space = 0,
        owner = system_program::ID,
        seeds = [b"vault", vault_config.key().as_ref()],
        bump
    )]
    pub vault: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct DepositSol<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [b"cfg", vault_config.owner.as_ref(), vault_config.agent.as_ref(), &vault_config.vault_id.to_le_bytes()],
        bump = vault_config.bump_config,
        has_one = owner @ ClawError::Unauthorized
    )]
    pub vault_config: Account<'info, VaultConfig>,

    /// CHECK: vault PDA (system-owned, no data)
    #[account(
        mut,
        seeds = [b"vault", vault_config.key().as_ref()],
        bump = vault_config.bump_vault
    )]
    pub vault: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct SetPolicy<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [b"cfg", vault_config.owner.as_ref(), vault_config.agent.as_ref(), &vault_config.vault_id.to_le_bytes()],
        bump = vault_config.bump_config
    )]
    pub vault_config: Account<'info, VaultConfig>,
}

#[derive(Accounts)]
pub struct SpendSol<'info> {
    pub agent: Signer<'info>,

    #[account(
        mut,
        seeds = [b"cfg", vault_config.owner.as_ref(), vault_config.agent.as_ref(), &vault_config.vault_id.to_le_bytes()],
        bump = vault_config.bump_config
    )]
    pub vault_config: Account<'info, VaultConfig>,

    /// CHECK: vault PDA (system-owned, no data)
    #[account(
        mut,
        seeds = [b"vault", vault_config.key().as_ref()],
        bump = vault_config.bump_vault
    )]
    pub vault: UncheckedAccount<'info>,

    /// Recipient can be any system account.
    #[account(mut)]
    pub recipient: SystemAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[error_code]
pub enum ClawError {
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Invalid amount")]
    InvalidAmount,
    #[msg("Invalid limit")]
    InvalidLimit,
    #[msg("Per-tx limit exceeded")]
    PerTxLimitExceeded,
    #[msg("Daily limit exceeded")]
    DailyLimitExceeded,
    #[msg("Math overflow")]
    MathOverflow,
}
