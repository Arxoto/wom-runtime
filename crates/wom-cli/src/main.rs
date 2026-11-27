use std::io::{self, BufRead, Write};

use anyhow::Result;

fn main() -> Result<()> {
    ctrlc::set_handler(|| {
        println!("\nquit!");
        std::process::exit(130);
    })?;

    let mut reader = io::stdin().lock();
    let mut input = String::new();

    // repl-cli
    loop {
        print!("input > ");
        io::stdout().flush()?;

        input.clear();
        match reader.read_line(&mut input)? {
            0 => {
                // EOF：Unix 下 Ctrl+D
                println!("\nbye!");
                return Ok(());
            }
            _ => {
                let command = input.trim();
                if command.is_empty() {
                    continue;
                }
                println!("run: {}", command);
            }
        }
    }
}
