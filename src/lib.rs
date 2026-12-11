//! users — print the login names of users currently logged in.
#![forbid(unsafe_code)]

use std::fs;

const UTMP_PATHS: &[&str] = &["/var/run/utmp", "/run/utmp"];
const UTMP_SIZE: usize = 384;
const USER_PROCESS: i16 = 7;

fn cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Unique logged-in user names, in first-seen order.
pub fn logged_in_users() -> Vec<String> {
    for p in UTMP_PATHS {
        if let Ok(data) = fs::read(p) {
            let mut out: Vec<String> = Vec::new();
            for rec in data.chunks_exact(UTMP_SIZE) {
                let ut_type = i16::from_ne_bytes([rec[0], rec[1]]);
                if ut_type != USER_PROCESS {
                    continue;
                }
                let user = cstr(&rec[44..76]);
                if !user.is_empty() && !out.contains(&user) {
                    out.push(user);
                }
            }
            return out;
        }
    }
    Vec::new()
}
