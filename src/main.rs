#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-fw — firmware pack CLI.
//!
//! Usage:
//!   sigmaos-fw scan [dir] [max]     # firmware inventory
//!   sigmaos-fw vendors [dir]        # vendor summary
//!   sigmaos-fw missing [dir]        # drivers lacking firmware
//!   sigmaos-fw total [dir]

use drivers_pack as lib;
use std::path::Path;
use std::process::ExitCode;

fn root(args: &[String]) -> &Path {
    args.get(2)
        .map(Path::new)
        .unwrap_or_else(|| Path::new("/lib/firmware"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("scan");
    let max: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5000);
    let files = lib::scan(root(&args), max);
    match cmd {
        "scan" => {
            for f in files.iter().take(50) {
                println!("{:<40} {:>10} {}", f.vendor, f.size, f.name);
            }
            if files.len() > 50 {
                println!("# ... {} more", files.len() - 50);
            }
            println!(
                "# {} file(s), {} bytes",
                files.len(),
                lib::total_size(&files)
            );
            ExitCode::SUCCESS
        }
        "vendors" => {
            let m = lib::vendor_summary(&files);
            for (v, (n, sz)) in m {
                println!("{v:<20} {n:>5} file(s) {sz:>12} bytes");
            }
            ExitCode::SUCCESS
        }
        "missing" => {
            let m = lib::missing_drivers(&files);
            for d in &m {
                println!("{d}");
            }
            println!("# {} driver(s) without firmware", m.len());
            ExitCode::SUCCESS
        }
        "total" => {
            println!("{} file(s), {} bytes", files.len(), lib::total_size(&files));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sigmaos-fw <scan|vendors|missing|total> [dir] [max]");
            ExitCode::from(2)
        }
    }
}
