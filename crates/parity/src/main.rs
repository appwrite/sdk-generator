//! Generates SDKs of the parity matrix: `parity <matrix> <document> <test|release> <output> <target>...`.

mod matrix;
mod probe;

use std::{error::Error, fs, path::Path, process::ExitCode};

use utopia_openapi::Specification;

use matrix::Matrix;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [matrix, document, mode, output, targets @ ..] = arguments.as_slice() else {
        return Err("Usage: parity <matrix> <document> <test|release> <output> <target>...".into());
    };

    let matrix: Matrix = serde_json::from_str(&fs::read_to_string(matrix)?)?;
    let specification = Specification::parse(&fs::read_to_string(document)?)?;
    for id in targets {
        let target = matrix.target(id).ok_or_else(|| format!("No SDK is called {id}"))?;
        matrix
            .generate(target, &specification, mode == "test", &Path::new(output).join(id))
            .map_err(|error| format!("{id}: {error}"))?;
    }
    Ok(())
}
