use std::process::Command;

fn main() {
    let git_hash = Command::new("git")
        .args(["rev-parse", "--short=8", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "dev".into());

    let rustc_ver = Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .nth(1)
                .unwrap_or("stable")
                .to_string()
        })
        .unwrap_or_else(|| "stable".into());

    println!("cargo:rustc-env=SHITDOWN_GIT_HASH={git_hash}");
    println!("cargo:rustc-env=SHITDOWN_RUSTC_VERSION={rustc_ver}");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=packaging/windows/shitdown.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/windows/shitdown.ico");
        res.set("ProductName", "shitdown");
        res.set("FileDescription", "shitdown");
        res.set("CompanyName", "shitdown.cc");
        let _ = res.compile();
    }
}
