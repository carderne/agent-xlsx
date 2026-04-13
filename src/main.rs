use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create an empty xlsx file
    Create { path: PathBuf },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Create { path } => {
            let book = umya_spreadsheet::new_file();
            umya_spreadsheet::writer::xlsx::write(&book, &path)
                .expect("Failed to write xlsx file");
            println!("Created {}", path.display());
        }
    }
}
