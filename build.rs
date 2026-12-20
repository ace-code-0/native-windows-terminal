use std::{env, fs, path::PathBuf, process::Command};

fn find_rc() -> PathBuf {
    if let Some(paths) = env::var_os("PATH") {
        for path in env::split_paths(&paths) {
            let rc = path.join("rc.exe");
            if rc.is_file() {
                return rc;
            }
        }
    }
    let root = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join("Windows Kits")
        .join("10")
        .join("bin");
    let mut versions: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    versions.sort();
    for version in versions.into_iter().rev() {
        for arch in ["x64", "arm64", "x86"] {
            let rc = version.join(arch).join("rc.exe");
            if rc.is_file() {
                return rc;
            }
        }
    }
    PathBuf::from("rc.exe")
}

fn main() {
    println!("cargo:rerun-if-changed=assets/nwt.ico");
    println!("cargo:rerun-if-changed=assets/nwt.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("nwt.res");
    let status = Command::new(find_rc())
        .current_dir("assets")
        .arg("/nologo")
        .arg("/fo")
        .arg(&output)
        .arg("nwt.rc")
        .status()
        .expect("Unable to execute Windows Resource Compiler");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg-bin=nwt={}", output.display());
}
