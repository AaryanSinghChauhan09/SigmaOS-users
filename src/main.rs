// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `users` port — faithful to GNU coreutils
//! users: permuting getopt_long with an empty optstring (only
//! --help/--version), optional FILE operand, utmp USER_PROCESS
//! listing with CHECK_PIDS on the default file.
#![forbid(unsafe_code)]

use sigmaos_users::{lc_messages_is_en, quote_locale, read_users};
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

const UTMP_FILE: &[u8] = b"/var/run/utmp";
const WTMP_FILE: &[u8] = b"/var/log/wtmp";

fn prog() -> Vec<u8> {
    env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"users".to_vec())
}

fn usage_full(p: &[u8], en_locale: bool) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"Usage: ");
    v.extend_from_slice(p);
    v.extend_from_slice(b" [OPTION]... [FILE]\nOutput who is currently logged in according to FILE.\nIf FILE is not specified, use ");
    v.extend_from_slice(UTMP_FILE);
    v.extend_from_slice(b".  ");
    v.extend_from_slice(WTMP_FILE);
    v.extend_from_slice(b" as FILE is common.\n\n      --help        display this help and exit\n      --version     output version information and exit\n\nGNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n");
    if !en_locale {
        v.extend_from_slice(
            b"Report any translation bugs to <https://translationproject.org/team/>\n",
        );
    }
    v.extend_from_slice(
        b"Full documentation <https://www.gnu.org/software/coreutils/users>\nor available locally via: info '(coreutils) users invocation'\n",
    );
    v
}

fn version() -> &'static str {
    "users (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by Joseph Arceneaux and David MacKenzie.\n"
}

fn try_help(p: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"Try '");
    out.extend_from_slice(p);
    out.extend_from_slice(b" --help' for more information.\n");
    out
}

fn opt_error(p: &[u8], msg: &[u8]) -> ExitCode {
    let mut err = io::stderr().lock();
    let _ = err.write_all(p);
    let _ = err.write_all(b": ");
    let _ = err.write_all(msg);
    let _ = err.write_all(b"\n");
    let _ = err.write_all(&try_help(p));
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let p = prog();
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();

    // parse_gnu_standard_options_only: permuting getopt_long, empty
    // optstring, longopts {help, version}.
    let mut operands: Vec<&[u8]> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == b"--" {
            operands.extend(args[i + 1..].iter().map(|x| x.as_slice()));
            break;
        }
        if a.len() >= 2 && a[0] == b'-' && a[1] == b'-' {
            let rest = &a[2..];
            let eqpos = rest.iter().position(|&b| b == b'=');
            let name = match eqpos {
                Some(pos) => &rest[..pos],
                None => rest,
            };
            const NAMES: [&str; 2] = ["help", "version"];
            let chosen = if let Some(k) = NAMES.iter().position(|n| n.as_bytes() == name) {
                Some(k)
            } else {
                let m: Vec<usize> = NAMES
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| n.as_bytes().starts_with(name))
                    .map(|(i, _)| i)
                    .collect();
                if m.len() == 1 {
                    Some(m[0])
                } else if m.is_empty() {
                    None
                } else {
                    let mut msg = Vec::new();
                    msg.extend_from_slice(b"option '--");
                    msg.extend_from_slice(rest);
                    msg.extend_from_slice(b"' is ambiguous; possibilities: ");
                    for (k, idx) in m.iter().enumerate() {
                        if k > 0 {
                            msg.push(b' ');
                        }
                        msg.extend_from_slice(b"'--");
                        msg.extend_from_slice(NAMES[*idx].as_bytes());
                        msg.push(b'\'');
                    }
                    return opt_error(&p, &msg);
                }
            };
            let k = match chosen {
                Some(k) => k,
                None => {
                    let mut msg = Vec::new();
                    msg.extend_from_slice(b"unrecognized option '--");
                    msg.extend_from_slice(rest);
                    msg.push(b'\'');
                    return opt_error(&p, &msg);
                }
            };
            if eqpos.is_some() {
                let mut msg = Vec::new();
                msg.extend_from_slice(b"option '--");
                msg.extend_from_slice(NAMES[k].as_bytes());
                msg.extend_from_slice(b"' doesn't allow an argument");
                return opt_error(&p, &msg);
            }
            if k == 0 {
                let mut out = io::stdout().lock();
                let _ = out.write_all(&usage_full(&p, lc_messages_is_en()));
                return ExitCode::SUCCESS;
            }
            let mut out = io::stdout().lock();
            let _ = out.write_all(version().as_bytes());
            return ExitCode::SUCCESS;
        }
        if a.len() >= 2 && a[0] == b'-' {
            let mut msg = Vec::new();
            msg.extend_from_slice(b"invalid option -- '");
            msg.push(a[1]);
            msg.push(b'\'');
            return opt_error(&p, &msg);
        }
        operands.push(a.as_slice());
        i += 1;
    }

    let (file, check_pids) = match operands.len() {
        0 => (UTMP_FILE.to_vec(), true),
        1 => (operands[0].to_vec(), false),
        _ => {
            // error(0,0,"extra operand %s", quote(argv[optind+1])) —
            // the SECOND operand is quoted.
            let mut err = io::stderr().lock();
            let _ = err.write_all(&p);
            let _ = err.write_all(b": extra operand ");
            let _ = err.write_all(&quote_locale(operands[1]));
            let _ = err.write_all(b"\n");
            let _ = err.write_all(&try_help(&p));
            return ExitCode::FAILURE;
        }
    };

    let names = read_users(&file, check_pids);
    if !names.is_empty() {
        let mut out = io::stdout().lock();
        for (i, n) in names.iter().enumerate() {
            let _ = out.write_all(n);
            let _ = out.write_all(if i + 1 < names.len() { b" " } else { b"\n" });
        }
    }
    ExitCode::SUCCESS
}
