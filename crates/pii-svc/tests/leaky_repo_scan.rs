//! The `pii-svc scan` binary over the vendored leaky-repo corpus.
//!
//! This is the binary-level half of the leaky-repo port: `pii-svc scan <corpus>` must walk the
//! corpus, report a credential finding for every file the pii-core manifest asserts, and exit 1
//! (the CI gate). The span-level assertions live in `crates/pii-core/tests/leaky_repo.rs`.
//!
//! The corpus is stored hex-encoded (it is upstream's public MIT test data of provider-shaped
//! fake secrets, and committing them as-is is refused by GitHub push protection), so this test
//! decodes it into `CARGO_TARGET_TMPDIR` before running the binary over it.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn pii_core_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pii-core/tests/fixtures")
}

fn corpus_root() -> PathBuf {
    pii_core_fixtures().join("leaky-repo")
}

/// upstream path -> sha256 of the decoded bytes.
fn upstream_sums() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(corpus_root().join("SHA256SUMS"))
        .expect("the corpus SHA256SUMS is vendored");
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (digest, rel) = l.split_once("  ").expect("sha256  path");
            (rel.trim().to_owned(), digest.to_owned())
        })
        .collect()
}

fn unhex(text: &str) -> Vec<u8> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(clean.len() % 2 == 0, "odd-length hex");
    (0..clean.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&clean[i..i + 2], 16).expect("hex digits"))
        .collect()
}

/// Materialise the decoded corpus once per test process; return its directory.
fn decoded_corpus() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("leaky-repo-decoded");
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear the previous decoded corpus");
        }
        for rel in upstream_sums().keys() {
            let hex =
                std::fs::read_to_string(corpus_root().join("encoded").join(format!("{rel}.hex")))
                    .expect("a vendored corpus file is readable");
            let out = dir.join(rel);
            std::fs::create_dir_all(out.parent().expect("a file has a parent")).expect("mkdir");
            std::fs::write(&out, unhex(&hex)).expect("write the decoded corpus file");
        }
        dir
    })
}

fn manifest_files() -> BTreeMap<String, BTreeSet<String>> {
    let text = std::fs::read_to_string(pii_core_fixtures().join("leaky-repo.manifest.tsv"))
        .expect("the leaky-repo manifest is checked in");
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 6, "manifest row shape");
        out.entry(f[2].to_owned())
            .or_default()
            .insert(f[1].to_owned());
    }
    out
}

/// `path:line  ENTITY [SECRET]` -> (corpus-relative file, entity).
fn findings(stdout: &str) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for line in stdout.lines() {
        let Some((path, rest)) = line.rsplit_once(':') else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let _line = parts.next();
        let Some(entity) = parts.next() else {
            continue;
        };
        let rel = path
            .split("leaky-repo-decoded/")
            .nth(1)
            .unwrap_or(path)
            .to_owned();
        out.insert((rel, entity.to_owned()));
    }
    out
}

fn scan() -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pii-svc"))
        .arg("scan")
        .arg(decoded_corpus())
        // the deterministic sweep only: no NER model to download, no identity denylist
        .env("PII_NER", "false")
        .env("PII_IDENTITY", "false")
        .env_remove("PII_RESONANCE")
        .output()
        .expect("pii-svc runs")
}

#[test]
fn the_binary_flags_every_manifest_file_and_fails_the_gate() {
    let out = scan();
    assert_eq!(
        out.status.code(),
        Some(1),
        "scan must exit 1 when credentials are found; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let found = findings(&stdout);
    let mut missing = Vec::new();
    for (file, entities) in manifest_files() {
        for entity in entities {
            if !found.contains(&(file.clone(), entity.clone())) {
                missing.push(format!("{file}: {entity}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "the binary did not report {} manifest finding(s): {missing:?}",
        missing.len()
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("scanned "), "no scan summary: {stderr}");
    assert!(
        stderr.contains("credential finding"),
        "no failure summary: {stderr}"
    );
}

#[test]
fn the_binary_scan_is_deterministic() {
    let a = scan();
    let b = scan();
    assert_eq!(a.status.code(), b.status.code());
    assert_eq!(a.stdout, b.stdout, "scan output differs between runs");
}
