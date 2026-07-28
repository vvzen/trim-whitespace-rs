use std::io::{Read, Write};

use clap::Parser;
use color_eyre::{
    Section,
    eyre::{self, Context},
};

mod trim;

use crate::trim::{v1, v2};

/// Trim trailing whitespace from files.
#[derive(Parser)]
#[command(author, version, about)]
struct Cli {
    /// Paths to the files you want to trim. Pass '-' to read from stdin instead.
    file_paths: Vec<String>,

    /// Update the given file in place instead of writing on stdout.
    #[arg(short, long, default_value_t = false)]
    in_place: bool,

    /// Use different algos for the trimming. Currently only used for perf tests.
    #[arg(short, long, default_value = "v2")]
    algo_choice: Option<AlgoChoice>,
}

#[derive(clap::ValueEnum, Clone, Default)]
enum AlgoChoice {
    V1,
    #[default]
    V2,
}

fn trim_stdin(algo_choice: &AlgoChoice) -> eyre::Result<Vec<u8>> {
    let mut stdin = std::io::stdin().lock();
    let mut buf = Vec::new();
    stdin.read_to_end(&mut buf)?;

    let trimmed = match algo_choice {
        AlgoChoice::V1 => v1::trim(&buf),
        AlgoChoice::V2 => v2::trim(&buf),
    };

    Ok(trimmed)
}

fn main() -> eyre::Result<()> {
    color_eyre::config::HookBuilder::default()
        .display_env_section(false) // Disables the env section which includes the ugly `RUST_BACKTRACE` portion
        .install()?;

    let cli = Cli::parse();

    let file_paths = cli.file_paths;
    if file_paths.is_empty() {
        return Err(eyre::Error::msg("Please provide at least 1 file path!"));
    }

    let read_from_stdin = file_paths[0] == "-";
    if read_from_stdin && cli.in_place {
        return Err(eyre::eyre!(
            "When reading from stdin, you cannot use --in-place"
        ))
        .with_warning(|| "If the input is fed from stdin, there is no file to edit in place.");
    }

    let algo_choice = cli.algo_choice.unwrap_or_default();

    // Edge case: read from stdin only, write to stdout only
    if read_from_stdin {
        let trimmed = trim_stdin(&algo_choice)?;
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(&trimmed)?;
        return Ok(());
    }

    for file_path in file_paths {
        // TODO: Skip failed files?
        let content = std::fs::read(&file_path)
            .with_context(|| format!("Failed to read file at '{}'", file_path))
            .with_suggestion(|| "Does the file exist and is readable?")?;

        let trimmed = match &algo_choice {
            AlgoChoice::V1 => v1::trim(&content),
            AlgoChoice::V2 => v2::trim(&content),
        };

        if cli.in_place {
            // TODO: `write` is not atomic. Perform an atomic write instead (write to temp file, then rename)
            std::fs::write(&file_path, trimmed)
                .with_context(|| format!("Failed to write back updates to '{}'", file_path))?;
        } else {
            eprintln!("-- Trimmed result of {} --", file_path);
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(&trimmed)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {

    use super::v2::trim;
    use assert_cmd::Command;
    use rstest::rstest;
    use std::path::PathBuf;

    fn load_test_files(input_path: PathBuf, output_path: PathBuf) -> (Vec<u8>, Vec<u8>) {
        let input_text = std::fs::read(input_path).unwrap();
        let expected_result = std::fs::read(output_path).unwrap();
        (input_text, expected_result)
    }

    #[rstest]
    #[case(b"hello, world ", b"hello, world")]
    #[case(b"hello, world    \n", b"hello, world\n")]
    #[case(
        b"hello, world    \n  bonjour, globe",
        b"hello, world\n  bonjour, globe"
    )]
    #[case(b"", b"")]
    #[case(b" - hello, there", b" - hello, there")]
    #[case(b"double  spaces within are fine", b"double  spaces within are fine")]
    #[case(b" \n", b"\n")]
    #[case(&[0x68, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x77, 0x6f, 0x72, 0x6c, 0x64, 0x20 ], b"hello world")]
    fn test_trim(#[case] input_text: &[u8], #[case] expected_result: &[u8]) {
        let result = trim(input_text);
        assert_eq!(result, expected_result);
    }

    #[rstest]
    fn test_multiple_lines(
        #[files("test-files/lorem/input.txt")] input_path: PathBuf,
        #[files("test-files/lorem/output.txt")] output_path: PathBuf,
    ) {
        let (input_text, expected_result) = load_test_files(input_path, output_path);
        let result = trim(&input_text);
        assert_eq!(result, expected_result);
    }

    #[rstest]
    fn test_trim_non_ascii(
        #[files("test-files/nonascii/input.txt")] input_path: PathBuf,
        #[files("test-files/nonascii/output.txt")] output_path: PathBuf,
    ) {
        let (input_text, expected_result) = load_test_files(input_path, output_path);
        let result = trim(&input_text);
        assert_eq!(result, expected_result);
    }

    #[rstest]
    fn test_trim_unicode(
        #[files("test-files/unicode/input.txt")] input_path: PathBuf,
        #[files("test-files/unicode/output.txt")] output_path: PathBuf,
    ) {
        let (input_text, expected_result) = load_test_files(input_path, output_path);
        let result = trim(&input_text);
        assert_eq!(result, expected_result);
    }

    #[test]
    fn test_run_from_stdin() {
        let mut cmd = Command::cargo_bin(assert_cmd::pkg_name!()).unwrap();
        cmd.arg("-")
            .write_stdin("hello, world   ")
            .assert()
            .success()
            .code(0)
            .stdout("hello, world");
    }

    #[rstest]
    #[case("test-files/lorem/input.txt", "test-files/lorem/output.txt")]
    #[case("test-files/nonascii/input.txt", "test-files/nonascii/output.txt")]
    #[case("test-files/unicode/input.txt", "test-files/unicode/output.txt")]
    fn test_run_against_one_file(#[case] input_path: &str, #[case] expected_path: &str) {
        let expected = std::fs::read_to_string(expected_path).expect("Failed to read test file");
        let mut cmd = Command::cargo_bin(assert_cmd::pkg_name!()).unwrap();
        cmd.arg(input_path)
            .assert()
            .success()
            .code(0)
            .stdout(expected);
    }

    #[rstest]
    fn test_run_against_multiple_files() {
        let input_paths = &[
            "test-files/lorem/input.txt",
            "test-files/nonascii/input.txt",
            "test-files/unicode/input.txt",
        ];

        let output_paths = &[
            "test-files/lorem/output.txt",
            "test-files/nonascii/output.txt",
            "test-files/unicode/output.txt",
        ];

        let mut expected = String::new();
        for file in output_paths {
            let content = std::fs::read_to_string(file).expect("Failed to read test file");
            expected.push_str(&content);
        }

        let mut cmd = Command::cargo_bin(assert_cmd::pkg_name!()).unwrap();
        cmd.args(input_paths)
            .assert()
            .success()
            .code(0)
            .stdout(expected);
    }

    #[test]
    fn test_in_place_cannot_work_with_stdin() {
        let mut cmd = Command::cargo_bin(assert_cmd::pkg_name!()).unwrap();
        cmd.arg("-").arg("--in-place").assert().failure().code(1);
    }
}
