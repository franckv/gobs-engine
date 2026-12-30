use std::{fs, io, process::Command};

const EXAMPLES_DIR: &str = "examples/src/bin/";
const NAME: &str = "all";

#[expect(clippy::print_stdout)]
fn main() -> io::Result<()> {
    let examples: Vec<String> = fs::read_dir(EXAMPLES_DIR)?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            entry
                .path()
                .file_stem()
                .map(|s| s.to_string_lossy().replace(EXAMPLES_DIR, ""))
        })
        .filter(|entry| entry != NAME)
        .collect();

    let default_config = "game.max_ticks=60";
    let config = match std::env::var("GOBS_CONFIG") {
        Ok(config) => format!("{default_config};{config}"),
        Err(_) => default_config.to_string(),
    };

    for example in examples {
        println!("example: {:?}", example);

        let status = Command::new("cargo")
            .args(["run", "--bin", &example])
            .env("GOBS_CONFIG", &config)
            .status()?;

        if !status.success() {
            return Err(io::Error::other(format!("status: {:?}", status)));
        }

        println!("status: {:?}", status);
    }

    Ok(())
}
