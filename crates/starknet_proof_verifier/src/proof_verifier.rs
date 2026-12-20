//! Proof verification using privacy_circuit_verify.

use std::sync::Arc;

use apollo_sizeof::SizeOf;
use privacy_circuit_verify::{verify_recursive_circuit, PrivacyProofOutput};
use serde::{Deserialize, Serialize};
use starknet_api::transaction::fields::{Proof, ProofFacts, ProofVersion};
use starknet_types_core::felt::Felt;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum VerifyProofError {
    #[error("Proof is empty.")]
    EmptyProof,
    #[error(transparent)]
    ProgramOutputError(#[from] ProgramOutputError),
<<<<<<< HEAD
    #[error(
        "Unsupported proof version: got {actual}, expected {v2}.",
        v2 = ProofVersion::V2,
    )]
||||||| 01e4b43fa6
    #[error(
        "Unsupported proof version: got {actual}, expected one of {v1}, {v2}.",
        v1 = ProofVersion::V1,
        v2 = ProofVersion::V2,
    )]
=======
    #[error("Unsupported proof version: got {actual}, expected {v2}.", v2 = ProofVersion::V2)]
>>>>>>> origin/main-v0.14.4
    InvalidProofVersion { actual: Felt },
    #[error("Proof facts too short: expected at least 3 elements, got {length}.")]
    ProofFactsTooShort { length: usize },
    #[error("Proof verification failed: {0}")]
    Verification(String),
}

impl PartialEq for VerifyProofError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::EmptyProof, Self::EmptyProof) => true,
            (Self::ProgramOutputError(lhs), Self::ProgramOutputError(rhs)) => lhs == rhs,
            (
                Self::InvalidProofVersion { actual: act_l },
                Self::InvalidProofVersion { actual: act_r },
            ) => act_l == act_r,
            (Self::Verification(lhs), Self::Verification(rhs)) => lhs == rhs,
            (Self::ProofFactsTooShort { length: l }, Self::ProofFactsTooShort { length: r }) => {
                l == r
            }
            _ => false,
        }
    }
}

/// Errors that can occur when converting program output to proof facts.
#[derive(Error, Debug, PartialEq)]
pub enum ProgramOutputError {
    #[error("Program output is empty")]
    Empty,
    #[error("Expected num_tasks to be 1, got {0}")]
    InvalidNumTasks(Felt),
    #[error(
        "Program output too short: expected at least 3 elements (num_tasks, output_size, ...), \
         got {0}"
    )]
    TooShort(usize),
}

/// Raw program output from the bootloader.
/// First element is the number of tasks, followed by the actual output.
#[derive(
    Clone, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, SizeOf,
)]
pub struct ProgramOutput(pub Arc<Vec<Felt>>);

impl ProgramOutput {
    /// Tries to convert ProgramOutput into ProofFacts.
    ///
    /// The bootloader output for a single task is:
    ///   `[num_tasks, output_size, program_hash, ...task_output...]`
    ///
    /// We replace `num_tasks` with `[PROOF_VERSION_V2, program_variant]` and skip `output_size`,
    /// which is a bootloader-internal field not part of the proof facts.
    pub fn try_into_proof_facts(
        &self,
        program_variant: Felt,
    ) -> Result<ProofFacts, ProgramOutputError> {
        let num_tasks = self.0.first().ok_or(ProgramOutputError::Empty)?;
        if *num_tasks != Felt::ONE {
            return Err(ProgramOutputError::InvalidNumTasks(*num_tasks));
        }
        // Need at least: num_tasks, output_size, and at least one task output field.
        if self.0.len() < 3 {
            return Err(ProgramOutputError::TooShort(self.0.len()));
        }
        // Add the proof version and variant markers in place of num_tasks.
        let mut facts = vec![ProofVersion::V2.as_felt()];
        facts.push(program_variant);
        // Skip num_tasks (index 0) and output_size (index 1); add the task output
        // (program_hash followed by the virtual OS output).
        facts.extend_from_slice(&self.0[2..]);
        Ok(ProofFacts(Arc::new(facts)))
    }
}

impl From<Vec<Felt>> for ProgramOutput {
    fn from(value: Vec<Felt>) -> Self {
        Self(Arc::new(value))
    }
}

/// Reconstructs the output preimage from proof facts for circuit verification.
///
/// Proof facts layout: `[PROOF_VERSION_V*, variant, program_hash, ...task_output]`
/// Output preimage layout: `[num_tasks=1, output_size, program_hash, ...task_output]`
/// where `output_size = task_content.len() + 1` (includes itself).
pub fn reconstruct_output_preimage(
    proof_facts: &ProofFacts,
) -> Result<Vec<Felt>, VerifyProofError> {
    // Proof facts must contain at least [PROOF_VERSION_V*, variant, program_hash].
    if proof_facts.0.len() < 3 {
        return Err(VerifyProofError::ProofFactsTooShort { length: proof_facts.0.len() });
    }
    // Skip PROOF_VERSION_V* (index 0) and variant (index 1).
    let task_content = &proof_facts.0[2..];
    let output_size = Felt::from(
        u64::try_from(task_content.len() + 1).expect("task content length exceeds u64::MAX"),
    );
    Ok([Felt::ONE, output_size].into_iter().chain(task_content.iter().copied()).collect())
}

/// Verifies a submitted proof against the proof facts using the circuit verifier.
///
<<<<<<< HEAD
/// The first element of `proof_facts` must be V2, verified via `privacy-circuit-verify-v2`.
||||||| 01e4b43fa6
/// The first element of `proof_facts` selects the circuit: V1 is verified via
/// `privacy-circuit-verify-v1` and V2 via `privacy-circuit-verify-v2`.
=======
/// The first element of `proof_facts` corresponds to the proof version: only V2 proofs are
/// supported.
>>>>>>> origin/main-v0.14.4
pub fn verify_proof(proof_facts: ProofFacts, proof: Proof) -> Result<(), VerifyProofError> {
    // Reject empty proof payloads before running the verifier.
    if proof.is_empty() {
        return Err(VerifyProofError::EmptyProof);
    }

    let proof_version_felt = proof_facts.0.first().copied().unwrap_or_default();
    if proof_version_felt != ProofVersion::V2.as_felt() {
        return Err(VerifyProofError::InvalidProofVersion { actual: proof_version_felt });
    }

    let output_preimage = reconstruct_output_preimage(&proof_facts)?;
    // TODO(Avi): Avoid cloning the proof.
    let proof_bytes = proof.0.to_vec();

<<<<<<< HEAD
    match proof_version {
        // V0 and V1 circuits were removed. Their proof facts are still tolerated by the blockifier,
        // gated per protocol version, so historical blocks stay replayable.
        ProofVersion::V0 | ProofVersion::V1 => {
            return Err(VerifyProofError::InvalidProofVersion { actual: proof_version_felt });
        }
        ProofVersion::V2 => {
            let proof_output = privacy_circuit_verify_v2::PrivacyProofOutput {
                proof: proof_bytes,
                output_preimage,
            };
            privacy_circuit_verify_v2::verify_recursive_circuit(&proof_output)
                .map_err(|e| VerifyProofError::Verification(e.to_string()))?;
        }
    }

    Ok(())
||||||| 01e4b43fa6
    match proof_version {
        // The V0 circuit was removed. V0 proof facts are still tolerated by the blockifier, gated
        // per protocol version, so historical blocks stay replayable.
        ProofVersion::V0 => {
            return Err(VerifyProofError::InvalidProofVersion { actual: proof_version_felt });
        }
        ProofVersion::V1 => {
            let proof_output = privacy_circuit_verify_v1::PrivacyProofOutput {
                proof: proof_bytes,
                output_preimage,
            };
            privacy_circuit_verify_v1::verify_recursive_circuit(&proof_output)
                .map_err(|e| VerifyProofError::Verification(e.to_string()))?;
        }
        ProofVersion::V2 => {
            let proof_output = privacy_circuit_verify_v2::PrivacyProofOutput {
                proof: proof_bytes,
                output_preimage,
            };
            privacy_circuit_verify_v2::verify_recursive_circuit(&proof_output)
                .map_err(|e| VerifyProofError::Verification(e.to_string()))?;
        }
    }

    Ok(())
=======
    let proof_output = PrivacyProofOutput { proof: proof_bytes, output_preimage };
    verify_recursive_circuit(&proof_output)
        .map_err(|e| VerifyProofError::Verification(e.to_string()))
>>>>>>> origin/main-v0.14.4
}
