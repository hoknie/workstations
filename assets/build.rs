use std::{env, fs, path::Path, process::Command};

fn npm(args: &[&str]) {
    let result = Command::new("npm")
        .current_dir("web")
        .args(args)
        .status()
        .expect("Install Node.js and npm to build the dashboard");
    assert!(
        result.success(),
        "Dashboard build failed: npm {}",
        args.join(" ")
    );
}

fn main() {
    // Watch the sources only. Generated assets and node_modules must not trigger rebuilds.
    for path in [
        "web/src",
        "web/index.html",
        "web/portal.html",
        "web/package.json",
        "web/package-lock.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let output = env::var_os("OUT_DIR").unwrap();
    let stamp = Path::new(&output).join("npm-lock");
    let lock = fs::read("web/package-lock.json").unwrap();
    if !Path::new("web/node_modules/.bin/esbuild").is_file()
        || fs::read(&stamp).is_ok_and(|previous| previous != lock)
    {
        npm(&["ci", "--no-audit", "--no-fund"]);
    }
    fs::write(stamp, lock).unwrap();
    npm(&["run", "build"]);
    for asset in ["app.js", "app.css", "portal.js", "portal.css"] {
        fs::copy(
            Path::new("web/dist").join(asset),
            Path::new(&output).join(asset),
        )
        .unwrap();
    }
}
