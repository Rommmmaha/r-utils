use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempHome(PathBuf);

impl TempHome {
    fn new(secrets: Option<&str>) -> Self {
        let path = std::env::temp_dir().join(format!(
            "r_env_test_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join(".config/r")).unwrap();
        if let Some(secrets) = secrets {
            fs::write(path.join(".config/r/secrets.json"), secrets).unwrap();
        }
        Self(path)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_r_env"))
            .args(args)
            .env("HOME", &self.0)
            .output()
            .unwrap()
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn exports_escaped_values() {
    let home = TempHome::new(Some(r#"{"A":"hello","B":"it's $HOME `x`\nline"}"#));
    let out = home.run(&["A", "B"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "export A='hello';\nexport B='it'\\''s $HOME `x`\nline';\n"
    );
}

#[test]
fn exec_passes_secret_in_environment() {
    let home = TempHome::new(Some(r#"{"TOKEN":"it's secret"}"#));
    let out = home.run(&["TOKEN", "--", "sh", "-c", r#"printf '%s' "$TOKEN""#]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "it's secret");
}

#[test]
fn rejects_invalid_keys() {
    let home = TempHome::new(Some(r#"{"A":"1"}"#));
    for key in [
        "1BAD", "BAD-NAME", "BAD.NAME", "BAD NAME", "BAD;rm", "Ü", "",
    ] {
        let out = home.run(&[key]);
        assert!(!out.status.success(), "key {key:?} accepted");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("invalid variable name"),
            "key {key:?}: {out:?}"
        );
    }
}

#[test]
fn rejects_missing_key_and_bad_secrets() {
    let missing = TempHome::new(Some(r#"{"A":"1"}"#));
    let out = missing.run(&["B"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("not found in secrets"));

    for (secrets, expected) in [
        ("not json", "Failed to parse"),
        ("[]", "must be a JSON object"),
        (r#"{"A":1}"#, "must be a string"),
    ] {
        let home = TempHome::new(Some(secrets));
        let out = home.run(&["A"]);
        assert!(!out.status.success(), "{secrets}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(expected),
            "{secrets}: {out:?}"
        );
    }
}

#[test]
fn requires_keys_and_command() {
    let home = TempHome::new(Some(r#"{"A":"1"}"#));
    let out = home.run(&[]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no keys specified"));

    let out = home.run(&["--", "true"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no keys specified before '--'"));

    let out = home.run(&["A", "--"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no command specified after '--'"));
}
