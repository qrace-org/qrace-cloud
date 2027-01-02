// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Whether a text is a circuit.

use qrace_control::qasm;

use super::error::FileError;
use crate::services::devices::Fault;

/// Refuses a text that is no OpenQASM 3, and says where it is not. It is read as the runner of a device reads it, which may
/// refuse it later all the same, as for a gate that the device does not have.
pub fn check_circuit(content: &str) -> Result<(), FileError> {
    let Err(error) = qasm::parse(content) else {
        return Ok(());
    };
    let position = error.position;
    Err(FileError::Faulty(Fault {
        message: error.message,
        circuit_index: None,
        line: position.map(|position| position.line.into()),
        column: position.map(|position| u64::from(position.column).saturating_sub(1)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circuit_and_an_empty_file_are_taken() {
        for content in ["", "OPENQASM 3.0;\nqubit q;\n", "qreg q[2]; h q[0];"] {
            assert!(check_circuit(content).is_ok(), "{content}");
        }
    }

    #[test]
    fn what_is_no_circuit_is_refused_with_the_place() {
        let Err(FileError::Faulty(fault)) = check_circuit("qubit q;\nimport numpy as np\n") else {
            panic!("it is taken");
        };
        assert_eq!(fault.line, Some(2), "{fault:?}");
        assert!(check_circuit("OPENQASM 2.0;\n").is_err());
        assert!(check_circuit("PK\u{3}\u{4}").is_err());
    }
}
