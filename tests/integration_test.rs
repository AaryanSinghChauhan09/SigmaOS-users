// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for the SigmaOS `users` port.

use pretty_assertions::assert_eq;
use sigmaos_users::{lc_messages_is_en, quote_locale, read_users};
use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

fn our_users(args: &[&[u8]]) -> std::process::Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_users"));
    c.arg0("users");
    c.env_clear();
    for a in args {
        c.arg(OsStr::from_bytes(a));
    }
    c.output().unwrap()
}

fn gnu_users(args: &[&[u8]]) -> std::process::Output {
    let mut c = Command::new("users");
    c.arg0("users");
    c.env_clear();
    for a in args {
        c.arg(OsStr::from_bytes(a));
    }
    c.output().unwrap()
}

/// Build a 384-byte glibc struct utmp record.
fn utmp_rec(ut_type: i16, pid: i32, user: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 384];
    r[0..2].copy_from_slice(&ut_type.to_ne_bytes());
    r[4..8].copy_from_slice(&pid.to_ne_bytes());
    let n = user.len().min(32);
    r[44..44 + n].copy_from_slice(&user[..n]);
    r
}

fn write_utmp(name: &str, records: &[Vec<u8>]) -> String {
    let path = format!("/tmp/sigmaos-users-test-{}", name);
    let mut f = std::fs::File::create(&path).unwrap();
    for r in records {
        f.write_all(r).unwrap();
    }
    path
}

#[test]
fn read_users_sorts_and_keeps_duplicates() {
    let path = write_utmp(
        "multi",
        &[
            utmp_rec(7, 999999, b"zoe"),
            utmp_rec(7, 999999, b"amy"),
            utmp_rec(7, 999999, b"zoe"),
            utmp_rec(8, 1, b"dead"),   // DEAD_PROCESS: filtered
            utmp_rec(2, 0, b"reboot"), // BOOT_TIME: filtered
        ],
    );
    let names = read_users(path.as_bytes(), false);
    assert_eq!(
        names,
        vec![b"amy".to_vec(), b"zoe".to_vec(), b"zoe".to_vec()]
    );
    std::fs::remove_file(&path).ok();
}

#[test]
fn read_users_trims_trailing_spaces() {
    let path = write_utmp(
        "spaces",
        &[utmp_rec(7, 999999, b"user   "), utmp_rec(7, 999999, b"   ")],
    );
    let names = read_users(path.as_bytes(), false);
    // "   " trims to an empty name which still occupies a slot.
    assert_eq!(names, vec![Vec::<u8>::new(), b"user".to_vec()]);
    std::fs::remove_file(&path).ok();
}

#[test]
fn read_users_missing_file_is_empty() {
    // getutent semantics: unreadable/missing file → zero entries.
    assert!(read_users(b"/nonexistent-utmp-file", false).is_empty());
    assert!(read_users(b"/tmp", false).is_empty());
}

#[test]
fn quote_locale_quotes() {
    let q = quote_locale(b"a b");
    assert!(q.starts_with(&[0x27]) || q.starts_with(&[0xE2]));
    assert!(q.ends_with(&[0x27]) || q.ends_with(&[0x99]));
}

#[test]
fn lc_messages_detection_runs() {
    let _ = lc_messages_is_en();
}

#[test]
fn gnu_parity_options() {
    let cases: Vec<Vec<&[u8]>> = vec![
        vec![b"--help"],
        vec![b"--version"],
        vec![b"--he"],
        vec![b"--=x"],
        vec![b"--bogus"],
        vec![b"--bogus=x"],
        vec![b"--help=x"],
        vec![b"-x"],
        vec![b"-h"],
        vec![b"foo", b"--version"],
    ];
    for args in cases {
        let g = gnu_users(&args);
        let m = our_users(&args);
        assert_eq!(
            (g.status.code(), g.stdout.clone(), g.stderr.clone()),
            (m.status.code(), m.stdout.clone(), m.stderr.clone()),
            "args: {:?}",
            args.iter()
                .map(|a| String::from_utf8_lossy(a))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn gnu_parity_utmp_files() {
    let multi = write_utmp(
        "parity",
        &[
            utmp_rec(7, 999999, b"zoe"),
            utmp_rec(7, 999999, b"amy"),
            utmp_rec(7, 999999, b"zoe"),
            utmp_rec(8, 1, b"dead"),
        ],
    );
    let empty = write_utmp("empty", &[]);
    for f in [multi.as_str(), empty.as_str(), "/nonexistent", "/tmp"] {
        let args: Vec<&[u8]> = vec![OsStr::new(f).as_bytes()];
        let g = gnu_users(&args);
        let m = our_users(&args);
        assert_eq!(
            (g.status.code(), g.stdout.clone(), g.stderr.clone()),
            (m.status.code(), m.stdout.clone(), m.stderr.clone()),
            "file: {}",
            f
        );
    }
    std::fs::remove_file(&multi).ok();
    std::fs::remove_file(&empty).ok();
}

#[test]
fn gnu_parity_extra_operand_locales() {
    for env in [
        &[("LANG", "C")][..],
        &[("LC_ALL", "C")][..],
        &[("LANG", "en_US.UTF-8")][..],
    ] {
        let mut g = Command::new("users");
        g.arg0("users").env_clear();
        for (k, v) in env {
            g.env(k, v);
        }
        let g = g.args(["/tmp", "extra"]).output().unwrap();
        let mut m = Command::new(env!("CARGO_BIN_EXE_users"));
        m.arg0("users").env_clear();
        for (k, v) in env {
            m.env(k, v);
        }
        let m = m.args(["/tmp", "extra"]).output().unwrap();
        assert_eq!(
            (g.status.code(), g.stdout.clone(), g.stderr.clone()),
            (m.status.code(), m.stdout.clone(), m.stderr.clone()),
            "env: {:?}",
            env
        );
    }
}
