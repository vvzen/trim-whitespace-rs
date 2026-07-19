use std::collections::VecDeque;
use std::io::{Read, Write};

use clap::Parser;
use color_eyre::{
    Section,
    eyre::{self, Context},
};

/// Trim trailing whitespace from files.
#[derive(Parser)]
#[command(author, version, about)]
struct Cli {
    /// Path to the file you want to trim. Pass '-' to read from stdin instead.
    file_path: String,

    /// Update the given file in place instead of writing on stdout.
    #[arg(short, long, default_value_t = false)]
    in_place: bool,

    /// Use different algos for the trimming. Currently only used for perf tests.
    #[arg(short, long, default_value = "v2")]
    algo_choice: Option<AlgoChoice>,
}

#[derive(clap::ValueEnum, Clone)]
enum AlgoChoice {
    V1,
    V2,
}

impl std::default::Default for AlgoChoice {
    fn default() -> Self {
        Self::V2
    }
}

fn is_whitespace_leading_to_newline(i: usize, buf: &[u8]) -> bool {
    let mut j = i;

    while let Some(current_byte) = buf.get(j) {
        // Found a newline? exit
        if *current_byte == b'\n' {
            break;
        }

        // No whitespace, exit
        if !current_byte.is_ascii_whitespace() {
            return false;
        }

        // Found, keep going..
        j += 1;
    }

    true
}

fn trim_v2(buf: &[u8]) -> VecDeque<u8> {
    let mut i = 0;
    let mut new_bytes = VecDeque::with_capacity(buf.len());

    let is_whitespace = |bytes: &VecDeque<u8>, index| bytes.get(index).is_some_and(|b| *b == b' ');

    while let Some(current_byte) = buf.get(i) {
        new_bytes.push_back(*current_byte);

        // Did we finish reading the current line?
        let next_byte = buf.get(i + 1);
        let reached_eol = next_byte.is_none() || next_byte.is_some_and(|v| *v == b'\n');

        // Navigate from the end and remove consecutive whitespaces
        if reached_eol {
            let mut j = new_bytes.len() - 1;
            let mut found_whitespace = is_whitespace(&new_bytes, j);

            while found_whitespace {
                new_bytes.pop_back();

                if j <= 0 {
                    break;
                }

                j -= 1;
                found_whitespace = is_whitespace(&new_bytes, j);
            }
        }

        i += 1;
    }

    new_bytes
}

fn trim(buf: &[u8]) -> Vec<u8> {
    let mut new_bytes = Vec::new();

    // TODO:
    // Easier algo:
    // Every time we find a whitespace, if it's close (on the right) to another newline
    // (or connected to a newline via series of whitespaces) then skip this byte.
    for (i, _) in buf.iter().enumerate() {
        let current_byte = buf[i];

        // Newline?
        if current_byte == b'\n' {
            new_bytes.push(current_byte);
            continue;
        }

        // FIXME: This is currently O(n**2) because we loop inside a loop.
        // I tried in v2 to get smarter, but I still didn't manage to fully
        // avoid the extra looping from the back.
        if !is_whitespace_leading_to_newline(i, buf) {
            new_bytes.push(current_byte);
        }
    }

    new_bytes
}

fn main() -> eyre::Result<()> {
    color_eyre::config::HookBuilder::default()
        .display_env_section(false) // Disables the env section which includes the ugly `RUST_BACKTRACE` portion
        .install()?;

    let cli = Cli::parse();

    let file_path = cli.file_path;

    let read_from_stdin = file_path == "-";
    if read_from_stdin && cli.in_place {
        return Err(eyre::eyre!(
            "When reading from stdin, you cannot use --in-place"
        ))
        .with_warning(|| "If the input is fed from stdin, there is no file to edit in place.");
    }

    let contents = if read_from_stdin {
        let mut stdin = std::io::stdin().lock();
        let mut buf = Vec::new();
        stdin.read_to_end(&mut buf)?;
        buf
    } else {
        std::fs::read(&file_path)
            .with_context(|| format!("Failed to read file at '{}'", file_path))
            .with_suggestion(|| "Does the file exist and is readable?")?
    };

    match cli.algo_choice.unwrap_or_default() {
        AlgoChoice::V1 => {
            let trimmed = trim(&contents);
            if cli.in_place {
                // TODO: `write` is not atomic. Perform an atomic write instead (write to temp file, then rename)
                std::fs::write(&file_path, trimmed)
                    .with_context(|| format!("Failed to write back updates to '{}'", file_path))?;
            } else {
                let mut stdout = std::io::stdout().lock();
                stdout.write_all(&trimmed)?;
            }
        }
        AlgoChoice::V2 => {
            let trimmed = trim_v2(&contents);
            let slice = trimmed.as_slices().0;
            if cli.in_place {
                // TODO: `write` is not atomic. Perform an atomic write instead (write to temp file, then rename)
                std::fs::write(&file_path, slice)
                    .with_context(|| format!("Failed to write back updates to '{}'", file_path))?;
            } else {
                let mut stdout = std::io::stdout().lock();
                stdout.write_all(slice)?;
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {

    use super::trim_v2 as trim;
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
}
