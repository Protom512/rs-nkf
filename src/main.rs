use anyhow::Result;
use clap::Parser;
use log::{debug, info};
use rnkf::{config::Config, process, Args}; // Import Config, Args, and the new process function

fn main() -> Result<()> {
    env_logger::init();

    info!("rsnkf application started");
    debug!("Parsing command line arguments...");
    let args = Args::parse();
    debug!("Raw arguments parsed: {:?}", args);

    let config = Config::from_args(args)?;
    debug!("Config created: {:?}", config);

    process(&config)?;

    info!("rnkf process completed successfully.");
    println!("rnkf process completed.");
    Ok(())
}
