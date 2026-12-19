#![forbid(unsafe_code)]
//! The working directory a call names: its spelling, its server, and the guest's `PWD`.
//!
//! WASI preview1 has no current directory. wasi-libc keeps one in the guest's own memory and makes
//! every relative name absolute before it calls the host, so the host cannot enter a directory for
//! the guest. The host sets `PWD` to the directory the call names, and each program built for the
//! catalog enters it as its first act, with one counted `stat`, or ends with status 125 and one
//! line on standard error. On WASI 0.2 the same value would feed the host's initial
//! directory and the guest's step would go.
//!
//! The rule is whole here so that every host applies one copy of it: a `cwd` is an absolute guest
//! path with no empty, `.` or `..` component and no trailing `/` (`/` itself is allowed); the
//! caller's environment holds no `PWD`, since `cwd` is the only way to say it; and a `cwd` other
//! than `/` lies under a root, grant or mount of the call's own. A runtime's built-in mount does
//! not serve one, and a folder that is only the parent of two grants is served by nothing.

use crate::error::CoreError;
use std::collections::BTreeMap;
use wasiverse_wasi_p1::MountSpec;

/// The environment variable the guest reads its working directory from.
pub const CWD_ENV: &str = "PWD";

/// The first words of the line a guest writes when it cannot enter its working directory.
pub const CANNOT_ENTER_PREFIX: &str = "wasiverse: cannot enter working directory ";

/// The status a guest exits with when it cannot enter its working directory.
pub const CANNOT_ENTER_STATUS: u8 = 125;

/// Refuse a `cwd` that is not an absolute guest path in the grant rule's spelling.
pub fn check_cwd_spelling(cwd: &str) -> Result<(), CoreError> {
    if cwd.contains('\0') {
        return Err(CoreError::InvalidCwd(
            "cwd must not contain a NUL character".to_string(),
        ));
    }
    if !cwd.starts_with('/') {
        return Err(CoreError::InvalidCwd(format!(
            "cwd must be an absolute sandbox path; got {cwd:?}"
        )));
    }
    if cwd == "/" {
        return Ok(());
    }
    if cwd[1..]
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(CoreError::InvalidCwd(format!(
            "cwd {cwd:?} is not a plain sandbox path: no empty, '.' or '..' component and no \
             trailing '/'"
        )));
    }
    Ok(())
}

/// Refuse a caller's environment that names `PWD` itself.
pub fn check_env_without_pwd(env: &BTreeMap<String, String>) -> Result<(), CoreError> {
    if env.contains_key(CWD_ENV) {
        return Err(CoreError::InvalidCwd(
            "env must not set PWD; name the working directory with cwd".to_string(),
        ));
    }
    Ok(())
}

/// Whether one of `served` (the guest paths of the call's own root, grants and mounts) serves
/// `cwd`: `/` always is; any other path must equal a served path or lie under one.
pub fn cwd_is_served<'a>(cwd: &str, served: impl IntoIterator<Item = &'a str>) -> bool {
    cwd == "/"
        || served.into_iter().any(|guest| {
            guest == "/"
                || cwd == guest
                || (cwd.starts_with(guest) && cwd.as_bytes().get(guest.len()) == Some(&b'/'))
        })
}

/// The whole rule, in the order a host reports it: the spelling, `PWD` in `env`, then the server.
pub fn check_cwd<'a>(
    cwd: Option<&str>,
    env: &BTreeMap<String, String>,
    served: impl IntoIterator<Item = &'a str>,
) -> Result<(), CoreError> {
    if let Some(dir) = cwd {
        check_cwd_spelling(dir)?;
    }
    check_env_without_pwd(env)?;
    if let Some(dir) = cwd
        && !cwd_is_served(dir, served)
    {
        return Err(CoreError::InvalidCwd(format!(
            "cwd {dir:?}: no root, grant or mount of this call serves it"
        )));
    }
    Ok(())
}

/// The guest paths that serve a `cwd` among a run's mounts: those of the call's own, whose file
/// calls count against `max_file_calls`. A runtime's built-in mounts do not count and do not serve.
pub fn served_sandbox_paths(mounts: &[MountSpec]) -> impl Iterator<Item = &str> {
    mounts
        .iter()
        .filter(|m| m.count_calls)
        .map(|m| m.guest_path.as_str())
}

/// Check a run's or session's `cwd` against its environment and mounts, then set `PWD` to it.
/// With `cwd` unset the environment is left as it is.
pub fn apply_cwd(
    cwd: Option<&str>,
    env: &mut BTreeMap<String, String>,
    mounts: &[MountSpec],
) -> Result<(), CoreError> {
    check_cwd(cwd, env, served_sandbox_paths(mounts))?;
    if let Some(dir) = cwd {
        env.insert(CWD_ENV.to_string(), dir.to_string());
    }
    Ok(())
}

/// Whether a session's first turn ended because its guest could not enter `cwd`: the turn quit
/// with status 125, wrote nothing to standard output, and its standard error is the step's one
/// line naming that directory.
pub fn is_cannot_enter(cwd: &str, exit_code: Option<u8>, stdout: &[u8], stderr: &[u8]) -> bool {
    let head = format!("{CANNOT_ENTER_PREFIX}{cwd}: ");
    exit_code == Some(CANNOT_ENTER_STATUS)
        && stdout.is_empty()
        && stderr.starts_with(head.as_bytes())
        && stderr.ends_with(b"\n")
        && !stderr[..stderr.len() - 1].contains(&b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_with(key: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(key.to_string(), "/x".to_string())])
    }

    #[test]
    fn spelling_accepts_root_and_plain_paths() {
        for ok in ["/", "/work", "/a/b/c", "/a.b/c-d"] {
            check_cwd_spelling(ok).unwrap();
        }
    }

    #[test]
    fn spelling_refuses_each_bad_form() {
        for bad in [
            "", "work", "./work", "/work/", "/a//b", "/a/./b", "/a/../b", "/..", "/.", "/a\0b",
        ] {
            assert!(
                matches!(check_cwd_spelling(bad), Err(CoreError::InvalidCwd(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn pwd_in_env_is_refused_and_names_cwd() {
        let err = check_env_without_pwd(&env_with("PWD")).unwrap_err();
        assert!(err.to_string().contains("cwd"), "{err}");
        check_env_without_pwd(&env_with("PWDX")).unwrap();
    }

    #[test]
    fn serving_follows_whole_components() {
        assert!(cwd_is_served("/", []));
        assert!(cwd_is_served("/data", ["/data"]));
        assert!(cwd_is_served("/data/work", ["/data"]));
        assert!(cwd_is_served("/anything", ["/"]));
        assert!(!cwd_is_served("/database", ["/data"]));
        assert!(!cwd_is_served("/data", ["/data/a", "/data/b"]));
        assert!(!cwd_is_served("/elsewhere", ["/data"]));
    }

    #[test]
    fn check_reports_spelling_before_pwd_before_server() {
        let pwd = env_with("PWD");
        let spelling = check_cwd(Some("rel"), &pwd, []).unwrap_err().to_string();
        assert!(spelling.contains("absolute"), "{spelling}");
        let env = check_cwd(Some("/nowhere"), &pwd, [])
            .unwrap_err()
            .to_string();
        assert!(env.contains("PWD"), "{env}");
        let none = BTreeMap::new();
        let server = check_cwd(Some("/nowhere"), &none, [])
            .unwrap_err()
            .to_string();
        assert!(server.contains("serves"), "{server}");
        check_cwd(None, &none, []).unwrap();
        assert!(check_cwd(None, &pwd, []).is_err());
    }

    #[test]
    fn cannot_enter_needs_the_status_the_line_and_nothing_else() {
        let line = b"wasiverse: cannot enter working directory /x: No such file or directory\n";
        assert!(is_cannot_enter("/x", Some(125), b"", line));
        assert!(!is_cannot_enter("/y", Some(125), b"", line));
        assert!(!is_cannot_enter("/x", Some(1), b"", line));
        assert!(!is_cannot_enter("/x", Some(125), b"out", line));
        assert!(!is_cannot_enter("/x", Some(125), b"", b"other\n"));
        let mut two = line.to_vec();
        two.extend_from_slice(b"more\n");
        assert!(!is_cannot_enter("/x", Some(125), b"", &two));
    }
}
