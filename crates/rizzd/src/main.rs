use clap::Parser;

#[tokio::main]
async fn main() {
    let cli = rizzd::cli::Cli::parse();
    std::process::exit(rizzd::cli::run(cli).await);
}
