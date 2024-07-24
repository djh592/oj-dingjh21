use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about, long_about)]
pub struct Cli {
    /// Path to the configuration file
    #[clap(short, long, value_name = "FILE")]
    pub config: PathBuf,

    /// Flush all data before starting the server
    #[clap(short, long = "flush-data")]
    pub flush_data: bool,
}
