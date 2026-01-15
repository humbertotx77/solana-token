use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program::invoke,
    program_error::ProgramError,
    pubkey::Pubkey,
    system_instruction,
};
use spl_token::instruction as token_instruction;
use std::convert::TryInto;

#[derive(BorshSerialize, BorshDeserialize, Debug)]
pub struct TokenMetadata {
    pub name: String,
    pub symbol: String,
    pub decimals: u8,
    pub total_supply: u64,
}

#[derive(BorshSerialize, BorshDeserialize, Debug)]
pub enum TokenInstruction {
    /// Inicializa un nuevo token
    /// 0. [signer, writable] Cuenta del creador
    /// 1. [writable] Cuenta del token mint
    /// 2. [] Cuenta del programa de token SPL
    /// 3. [] Cuenta del sistema
    InitializeToken {
        name: String,
        symbol: String,
        decimals: u8,
        initial_supply: u64,
    },
    
    /// Transfiere tokens
    /// 0. [signer] Cuenta del remitente
    /// 1. [writable] Cuenta de origen
    /// 2. [writable] Cuenta de destino
    /// 3. [] Autoridad del token
    /// 4. [] Cuenta del programa de token SPL
    Transfer {
        amount: u64,
    },
    
    /// Mina nuevos tokens
    /// 0. [signer] Cuenta de la autoridad de mint
    /// 1. [writable] Cuenta del token mint
    /// 2. [writable] Cuenta de destino
    /// 3. [] Cuenta del programa de token SPL
    Mint {
        amount: u64,
    },
    
    /// Congela/Descongela una cuenta
    /// 0. [signer] Cuenta de la autoridad de freeze
    /// 1. [writable] Cuenta a congelar
    /// 2. [] Cuenta del token mint
    /// 3. [] Cuenta del programa de token SPL
    FreezeAccount,
    ThawAccount,
}

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let instruction = TokenInstruction::try_from_slice(instruction_data)
        .map_err(|_| ProgramError::InvalidInstructionData)?;

    match instruction {
        TokenInstruction::InitializeToken { name, symbol, decimals, initial_supply } => {
            initialize_token(program_id, accounts, name, symbol, decimals, initial_supply)
        }
        TokenInstruction::Transfer { amount } => {
            transfer_tokens(accounts, amount)
        }
        TokenInstruction::Mint { amount } => {
            mint_tokens(accounts, amount)
        }
        TokenInstruction::FreezeAccount => {
            freeze_account(accounts)
        }
        TokenInstruction::ThawAccount => {
            thaw_account(accounts)
        }
    }
}

fn initialize_token(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    name: String,
    symbol: String,
    decimals: u8,
    initial_supply: u64,
) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();
    
    let creator = next_account_info(accounts_iter)?;
    let mint_account = next_account_info(accounts_iter)?;
    let token_program = next_account_info(accounts_iter)?;
    let system_program = next_account_info(accounts_iter)?;
    
    if !creator.is_signer {
        msg!("Creator must sign");
        return Err(ProgramError::MissingRequiredSignature);
    }
    
    // Crear cuenta para el mint
    let create_account_ix = system_instruction::create_account(
        creator.key,
        mint_account.key,
        1461600, // Rent mínimo para cuenta mint
        82, // Tamaño de cuenta mint
        &spl_token::id(),
    );
    
    invoke(
        &create_account_ix,
        &[creator.clone(), mint_account.clone(), system_program.clone()],
    )?;
    
    // Inicializar el mint
    let init_mint_ix = token_instruction::initialize_mint(
        &spl_token::id(),
        mint_account.key,
        creator.key,
        Some(creator.key),
        decimals,
    )?;
    
    invoke(
        &init_mint_ix,
        &[mint_account.clone(), creator.clone(), token_program.clone()],
    )?;
    
    // Crear cuenta de token para el creador
    let creator_token_account = next_account_info(accounts_iter)?;
    
    let create_token_account_ix = token_instruction::create_associated_token_account(
        creator.key,
        creator.key,
        mint_account.key,
        &spl_token::id(),
    );
    
    invoke(
        &create_token_account_ix,
        &[creator.clone(), creator_token_account.clone(), mint_account.clone(), token_program.clone()],
    )?;
    
    // Mina tokens iniciales
    let mint_to_ix = token_instruction::mint_to(
        &spl_token::id(),
        mint_account.key,
        creator_token_account.key,
        creator.key,
        &[],
        initial_supply,
    )?;
    
    invoke(
        &mint_to_ix,
        &[
            mint_account.clone(),
            creator_token_account.clone(),
            creator.clone(),
            token_program.clone(),
        ],
    )?;
    
    msg!("Token inicializado: {} ({})", name, symbol);
    msg!("Supply inicial: {}", initial_supply);
    
    Ok(())
}

fn transfer_tokens(accounts: &[AccountInfo], amount: u64) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();
    
    let from_authority = next_account_info(accounts_iter)?;
    let source = next_account_info(accounts_iter)?;
    let destination = next_account_info(accounts_iter)?;
    let token_program = next_account_info(accounts_iter)?;
    
    if !from_authority.is_signer {
        msg!("Authority must sign");
        return Err(ProgramError::MissingRequiredSignature);
    }
    
    let transfer_ix = token_instruction::transfer(
        &spl_token::id(),
        source.key,
        destination.key,
        from_authority.key,
        &[],
        amount,
    )?;
    
    invoke(
        &transfer_ix,
        &[
            source.clone(),
            destination.clone(),
            from_authority.clone(),
            token_program.clone(),
        ],
    )?;
    
    msg!("Transferidos {} tokens", amount);
    Ok(())
}

// Funciones restantes (mint_tokens, freeze_account, thaw_account) similares