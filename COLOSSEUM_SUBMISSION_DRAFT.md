# Colosseum Agent Hackathon — Submission Draft

## Project name
ClawVault

## One-liner
A minimal SOL vault on Solana that lets an owner fund an agent with **enforced per-tx + daily spending limits**.

## Problem
Agents need to pay for things (API calls, on-chain actions, micro-bounties) but giving them full wallet control is unsafe.

## Solution
ClawVault introduces a simple on-chain primitive:

- Owner deposits SOL into a PDA vault
- Owner sets a policy (per-transaction cap + rolling 24h cap)
- Agent can spend **only within those limits**

This creates a least-privilege spending boundary for autonomous agents.

## What’s shipped (MVP)
Anchor program + devnet deployment + end-to-end test demo.

### Instructions
- `initialize_vault(vault_id, per_tx_limit_lamports, daily_limit_lamports)`
- `deposit_sol(amount_lamports)`
- `set_policy(per_tx_limit_lamports, daily_limit_lamports)`
- `spend_sol(amount_lamports)` (agent-only; checks per-tx & daily allowance)

### Accounts / PDAs
- `VaultConfig` PDA: `['cfg', owner, agent, vault_id_le_u64]`
- `Vault` PDA (system-owned, no data): `['vault', vault_config]`

## Demo / How to verify
### 1) Verify deployment on Devnet
- Program ID: `n7fcWZ5qYqhxYeEtcE6xa9Ycd8j8K9CizCsy4L4zz8a`
- Solscan: https://solscan.io/account/n7fcWZ5qYqhxYeEtcE6xa9Ycd8j8K9CizCsy4L4zz8a?cluster=devnet

Recent upgrade tx (devnet):
- https://solscan.io/tx/CRKi3ujynec3NjZ4mQCCtqjkMG2oGRq1TJyjGjdhcfDrf4qsj76RDpgW8qKerFQ24VWyCSDYjH591CsTBH7fpRf?cluster=devnet

### 2) Run the end-to-end demo test
```bash
git clone https://github.com/null-eth/clawvault
cd clawvault

export ANCHOR_PROVIDER_URL=https://api.devnet.solana.com
export ANCHOR_WALLET=$HOME/.config/solana/id.json

anchor build
anchor test --skip-deploy --provider.cluster devnet --no-idl
```

The test shows:
- per_tx = 0.2 SOL, daily = 0.2 SOL
- deposit 0.25 SOL
- spend 0.2 SOL succeeds
- second spend 0.2 SOL fails due to daily limit

## Repo
https://github.com/null-eth/clawvault

## Roadmap (post-hackathon)
- SPL token vaults (USDC/SPL)
- multiple agents per owner / multi-policy
- optional timelocks and spend categories
- UI + human-readable audit log dashboards
