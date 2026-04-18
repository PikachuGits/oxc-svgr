use clap::Parser;

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let args = oxc_svgr::cli::Args::parse();
    oxc_svgr::cli::run(args)
}
