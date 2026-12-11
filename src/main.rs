#![forbid(unsafe_code)]
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        println!("Usage: users [OPTION]... [FILE]\n\nPrint the login names of users logged in according to FILE.\nWith no FILE, use /var/run/utmp.\n\n      --help        display this help and exit\n      --version     output version information and exit");
        return ExitCode::SUCCESS;
    }
    let users = if args.is_empty() {
        sigmaos_users::logged_in_users()
    } else {
        // FILE operand: parse utmp-format file
        match std::fs::read(&args[0]) {
            Ok(data) => {
                let mut out: Vec<String> = Vec::new();
                for rec in data.chunks_exact(384) {
                    let t = i16::from_ne_bytes([rec[0], rec[1]]);
                    if t != 7 {
                        continue;
                    }
                    let end = rec[44..76].iter().position(|&b| b == 0).unwrap_or(32);
                    let u = String::from_utf8_lossy(&rec[44..44 + end]).into_owned();
                    if !u.is_empty() && !out.contains(&u) {
                        out.push(u);
                    }
                }
                out
            }
            Err(e) => {
                eprintln!("users: {}: {e}", args[0]);
                return ExitCode::from(1);
            }
        }
    };
    if !users.is_empty() {
        println!("{}", users.join(" "));
    }
    ExitCode::SUCCESS
}
