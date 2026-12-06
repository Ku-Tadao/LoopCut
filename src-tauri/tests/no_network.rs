//! LoopCut makes no network calls, so no HTTP, TLS or updater crate may be in the app's
//! dependencies on either platform it ships for. (Tauri pulls reqwest only for Android and iOS.)

use std::process::Command;

const FORBIDDEN: &[&str] = &[
    "reqwest",
    "hyper",
    "h2",
    "ureq",
    "curl",
    "isahc",
    "attohttpc",
    "surf",
    "native-tls",
    "rustls",
    "openssl",
    "tauri-plugin-http",
    "tauri-plugin-updater",
];

#[test]
fn no_network_crate_is_linked_on_windows_or_macos() {
    for target in ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"] {
        let out = Command::new(env!("CARGO"))
            .args([
                "tree", "-p", "loopcut", "-e", "normal", "--prefix", "none", "--target", target,
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "cargo tree failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let tree = String::from_utf8_lossy(&out.stdout);
        let found: Vec<_> = tree
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| FORBIDDEN.contains(name))
            .collect();
        assert!(found.is_empty(), "network crates on {target}: {found:?}");
    }
}
