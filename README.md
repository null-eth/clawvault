# ClawVault — Agent Allowances on Solana (SOL Vault)

ClawVault is a minimal, auditable **SOL vault** for agent workflows on Solana.

It lets an **owner** deposit SOL into a Program Derived Address (PDA) and authorize an **agent** to spend from that vault under strict, on-chain **allowance policy**:

- **Per-transaction limit** (e.g. 0.2 SOL max per spend)
- **Daily limit** (rolling 24h window; e.g. 0.2 SOL total per day)

This is an MVP focused on correctness and demo-ability. SPL tokens / USDC can be added later.

## Why this matters
Agent systems need a safer primitive than “give the bot your wallet”. A vault with explicit, enforced spend caps enables:

- least-privilege spend authority
- predictable risk exposure
- simpler auditability (policy + spending is on-chain)

## Deployed program (Devnet)
- **Program ID:** `n7fcWZ5qYqhxYeEtcE6xa9Ycd8j8K9CizCsy4L4zz8a`

Verify on Solscan (devnet):
- https://solscan.io/account/n7fcWZ5qYqhxYeEtcE6xa9Ycd8j8K9CizCsy4L4zz8a?cluster=devnet

> Note: the deploy uses `anchor deploy --no-idl` to avoid devnet IDL-buffer sizing issues in this environment.

## Design overview
### Accounts
- `VaultConfig` (PDA)
  - seeds: `['cfg', owner, agent, vault_id_le_u64]`
  - stores: owner, agent, vault_id, per-tx limit, daily limit, rolling window state

- `Vault` (PDA) — a **system-owned** account that holds lamports
  - seeds: `['vault', vault_config]`
  - **space=0** and owned by the system program; it’s used purely as a lamport container

### Instructions
- `initialize_vault(vault_id, per_tx_limit_lamports, daily_limit_lamports)`
  - creates `VaultConfig` + `Vault`
  - sets initial limits and initializes the rolling window

- `deposit_sol(amount_lamports)`
  - transfers SOL from owner → vault PDA

- `set_policy(per_tx_limit_lamports, daily_limit_lamports)`
  - owner-only policy update

- `spend_sol(amount_lamports)`
  - agent-only spend
  - enforces:
    - `amount <= per_tx_limit`
    - rolling 24h window reset
    - `spent_in_window + amount <= daily_limit`
  - transfers SOL from vault PDA → recipient via PDA signer seeds

## Demo (end-to-end)
The included test is the demo:

1. initializes a vault with **per_tx = 0.2 SOL**, **daily = 0.2 SOL**
2. deposits **0.25 SOL**
3. spends **0.2 SOL** (OK)
4. attempts to spend **0.2 SOL** again (FAILS due to daily limit)

### Run the demo against Devnet
Prereqs:
- Solana CLI installed
- Anchor installed
- funded devnet wallet at `~/.config/solana/id.json`

Commands:

```bash
cd clawvault
export ANCHOR_PROVIDER_URL=https://api.devnet.solana.com
export ANCHOR_WALLET=$HOME/.config/solana/id.json

# build
anchor build

# run demo test (does not redeploy)
anchor test --skip-deploy --provider.cluster devnet --no-idl
```

## Parameters for this submission
This repo/demo is configured to showcase a conservative allowance policy:
- **per_tx:** 0.2 SOL
- **daily:** 0.2 SOL

These are just demo values; the owner can set any limits.

## Security notes (MVP)
- The vault is system-owned (no data). This is required because system transfers fail when the `from` account carries data.
- `VaultConfig` PDA ties policy to (owner, agent, vault_id), enabling multiple vaults per owner/agent.
- Rolling window is based on on-chain clock (`Clock::get()?.unix_timestamp`).

## Repo structure
- `programs/clawvault/` — Anchor program
- `tests/clawvault.ts` — devnet demo test

## License
MIT
