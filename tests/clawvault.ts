import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { Clawvault } from "../target/types/clawvault";
import { expect } from "chai";

// Demo constants
const LAMPORTS_PER_SOL = 1_000_000_000;
const PER_TX = 0.2 * LAMPORTS_PER_SOL;
const DAILY = 0.2 * LAMPORTS_PER_SOL;

describe("clawvault (SOL vault MVP)", () => {
  // Uses ANCHOR_PROVIDER_URL + ANCHOR_WALLET (AnchorProvider.env())
  anchor.setProvider(anchor.AnchorProvider.env());

  const program = anchor.workspace.clawvault as Program<Clawvault>;
  const provider = anchor.getProvider() as anchor.AnchorProvider;

  it("initialize -> deposit -> spend within limits -> reject over daily", async () => {
    const owner = provider.wallet.publicKey;
    const agent = owner; // demo: agent == owner key

    const recipient = anchor.web3.Keypair.generate();

    // Derive PDAs
    const vaultId = new anchor.BN(Date.now());

    const [vaultConfigPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [
        Buffer.from("cfg"),
        owner.toBuffer(),
        agent.toBuffer(),
        vaultId.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    );

    const [vaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault"), vaultConfigPda.toBuffer()],
      program.programId
    );

    // 1) Initialize vault
    await program.methods
      .initializeVault(vaultId, new anchor.BN(PER_TX), new anchor.BN(DAILY))
      .accounts({
        owner,
        agent,
        vaultConfig: vaultConfigPda,
        vault: vaultPda,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    // 2) Deposit SOL (0.25 SOL)
    await program.methods
      .depositSol(new anchor.BN(0.25 * LAMPORTS_PER_SOL))
      .accounts({
        owner,
        vaultConfig: vaultConfigPda,
        vault: vaultPda,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    // 3) Spend 0.2 SOL -> OK
    await program.methods
      .spendSol(new anchor.BN(PER_TX))
      .accounts({
        agent: owner,
        vaultConfig: vaultConfigPda,
        vault: vaultPda,
        recipient: recipient.publicKey,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    // Recipient should have received lamports
    const recipientBal = await provider.connection.getBalance(recipient.publicKey);
    expect(recipientBal).to.equal(PER_TX);

    // 4) Spend again 0.2 SOL -> should FAIL (daily limit = 0.2)
    let threw = false;
    try {
      await program.methods
        .spendSol(new anchor.BN(PER_TX))
        .accounts({
          agent: owner,
          vaultConfig: vaultConfigPda,
          vault: vaultPda,
          recipient: recipient.publicKey,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .rpc();
    } catch (e) {
      threw = true;
    }
    expect(threw).to.equal(true);
  });
});
