use std::fs;
use std::io;
use std::path::Path;

const MAX_PACKAGE_DEPTH: usize = 64;
const MAX_PACKAGE_ENTRIES: usize = 20_000;
const MAX_PACKAGE_BYTES: u64 = 100 * 1024 * 1024;

/// Checks package trees before they are copied or offered for installation.
pub(super) fn inspect_package_tree(root: &Path, reject_sensitive_names: bool) -> io::Result<()> {
    let mut entries = 0usize;
    let mut total_bytes = 0u64;
    inspect_entry(
        root,
        0,
        &mut entries,
        &mut total_bytes,
        reject_sensitive_names,
    )
}

fn inspect_entry(
    path: &Path,
    depth: usize,
    entries: &mut usize,
    total_bytes: &mut u64,
    reject_sensitive_names: bool,
) -> io::Result<()> {
    if depth > MAX_PACKAGE_DEPTH {
        return Err(invalid_package(
            "package exceeds the maximum directory depth (64)",
        ));
    }
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(invalid_package("package must not contain symbolic links"));
    }

    *entries += 1;
    if *entries > MAX_PACKAGE_ENTRIES {
        return Err(invalid_package(
            "package exceeds the maximum entry count (20,000)",
        ));
    }
    if let Some(name) = path.file_name().and_then(|name| name.to_str())
        && reject_sensitive_names
        && is_sensitive_filename(name)
    {
        return Err(invalid_package(format!(
            "sensitive-looking file '{}' must be removed before publishing",
            path.display()
        )));
    }

    if metadata.is_file() {
        *total_bytes = total_bytes.saturating_add(metadata.len());
        if *total_bytes > MAX_PACKAGE_BYTES {
            return Err(invalid_package(
                "package exceeds the maximum size (100 MiB)",
            ));
        }
        if reject_sensitive_names && contains_secret_marker(&fs::read(path)?) {
            return Err(invalid_package(format!(
                "file '{}' appears to contain a credential; remove it before publishing",
                path.display()
            )));
        }
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(invalid_package("package contains an unsupported file type"));
    }
    for entry in fs::read_dir(path)? {
        inspect_entry(
            &entry?.path(),
            depth + 1,
            entries,
            total_bytes,
            reject_sensitive_names,
        )?;
    }
    Ok(())
}

fn is_sensitive_filename(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if [".env.example", ".env.sample", ".env.template"]
        .iter()
        .any(|allowed| name == *allowed)
    {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || name == ".npmrc"
        || name == "credentials"
        || name == "credentials.json"
        || name == "id_rsa"
        || name == "id_ed25519"
        || name.ends_with(".pem")
        || name.ends_with(".key")
}

fn contains_secret_marker(contents: &[u8]) -> bool {
    const PRIVATE_KEY_MARKERS: [&[u8]; 5] = [
        b"-----BEGIN PRIVATE KEY-----",
        b"-----BEGIN RSA PRIVATE KEY-----",
        b"-----BEGIN EC PRIVATE KEY-----",
        b"-----BEGIN OPENSSH PRIVATE KEY-----",
        b"-----BEGIN DSA PRIVATE KEY-----",
    ];
    if PRIVATE_KEY_MARKERS.iter().any(|marker| {
        contents
            .windows(marker.len())
            .any(|window| window == *marker)
    }) {
        return true;
    }

    [
        (b"AKIA".as_slice(), 16, 16),
        (b"ghp_".as_slice(), 30, 120),
        (b"gho_".as_slice(), 30, 120),
        (b"ghu_".as_slice(), 30, 120),
        (b"ghs_".as_slice(), 30, 120),
        (b"github_pat_".as_slice(), 30, 160),
        (b"AIza".as_slice(), 35, 40),
        (b"xoxb-".as_slice(), 20, 160),
        (b"sk_live_".as_slice(), 20, 160),
        (b"sk_test_".as_slice(), 20, 160),
        (b"sk-proj-".as_slice(), 24, 200),
        (b"sk-ant-".as_slice(), 24, 200),
    ]
    .iter()
    .any(|(prefix, min_length, max_length)| {
        contains_token_after(contents, prefix, *min_length, *max_length)
    })
}

fn contains_token_after(
    contents: &[u8],
    prefix: &[u8],
    min_length: usize,
    max_length: usize,
) -> bool {
    contents
        .windows(prefix.len())
        .enumerate()
        .filter(|(_, window)| *window == prefix)
        .any(|(index, _)| {
            let token = contents[index + prefix.len()..]
                .iter()
                .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_' || **byte == b'-')
                .count();
            (min_length..=max_length).contains(&token)
        })
}

fn invalid_package(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_PACKAGE_BYTES, contains_secret_marker, inspect_package_tree, is_sensitive_filename,
    };
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestDirectory(std::path::PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "aihub-safety-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("create test directory");
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn blocks_common_secret_files_but_allows_templates() {
        assert!(is_sensitive_filename(".env"));
        assert!(is_sensitive_filename("credentials.json"));
        assert!(is_sensitive_filename("server.pem"));
        assert!(!is_sensitive_filename(".env.example"));
        assert!(!is_sensitive_filename("README.md"));
    }

    #[test]
    fn detects_known_private_key_and_token_markers() {
        assert!(contains_secret_marker(
            b"-----BEGIN OPENSSH PRIVATE KEY-----\nsecret"
        ));
        assert!(contains_secret_marker(
            b"token=ghp_abcdefghijklmnopqrstuvwxyz1234567890"
        ));
        assert!(contains_secret_marker(
            b"AWS_ACCESS_KEY_ID=AKIA1234567890ABCDEF"
        ));
    }

    #[test]
    fn ignores_plain_resource_text() {
        assert!(!contains_secret_marker(
            b"A skill describing how to configure an API key."
        ));
    }

    #[test]
    fn rejects_package_trees_deeper_than_the_limit() {
        let temp = TestDirectory::new();
        let mut current = temp.0.clone();
        for _ in 0..65 {
            current.push("x");
            fs::create_dir(&current).expect("create nested directory");
        }

        let error = inspect_package_tree(&temp.0, false).expect_err("deep tree must be rejected");

        assert!(error.to_string().contains("maximum directory depth"));
    }

    #[test]
    fn rejects_package_files_larger_than_the_limit() {
        let temp = TestDirectory::new();
        let large_file = temp.0.join("large-resource.bin");
        fs::File::create(&large_file)
            .expect("create sparse file")
            .set_len(MAX_PACKAGE_BYTES + 1)
            .expect("extend sparse file");

        let error =
            inspect_package_tree(&large_file, false).expect_err("large file must be rejected");

        assert!(error.to_string().contains("maximum size"));
    }
}
