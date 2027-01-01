//! Fail-closed Linux process isolation for both compilation and execution.
//! No player-controlled program is invoked directly on the host.
use std::path::Path;
use tokio::process::Command;

#[cfg(target_os = "linux")]
fn base() -> Result<Command, String> {
    if !Path::new("/usr/bin/bwrap").is_file() || !Path::new("/usr/bin/prlimit").is_file() {
        return Err("Linux sandbox unavailable: install bubblewrap and util-linux. Player code will not run without isolation.".into());
    }
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.env_clear().args([
        // Ubuntu's bubblewrap treats --unshare-all's user namespace as
        // optional. Require it explicitly so --disable-userns is accepted
        // and isolation cannot silently degrade.
        "--unshare-all", "--unshare-user", "--disable-userns", "--new-session", "--die-with-parent",
        "--cap-drop", "ALL", "--clearenv", "--setenv", "PATH", "/usr/bin:/bin",
        "--setenv", "HOME", "/tmp", "--setenv", "TMPDIR", "/tmp",
        "--ro-bind", "/usr", "/usr",
        "--ro-bind-try", "/lib", "/lib",
        "--ro-bind-try", "/lib64", "/lib64",
        "--ro-bind-try", "/bin", "/bin",
        "--proc", "/proc", "--dev", "/dev",
        "--size", "134217728", "--tmpfs", "/tmp",
        "--chdir", "/tmp",
    ]);
    Ok(cmd)
}

#[cfg(target_os = "linux")]
fn limit(cmd: &mut Command, compiler: bool) {
    // All child processes inherit these hard limits. The PID namespace and
    // death-on-parent exit also remove descendants on cancellation/timeouts.
    cmd.args(["--", "/usr/bin/prlimit", "--core=0:0", "--nofile=128:128",
        "--nproc=256:256", "--fsize=67108864:67108864"]);
    if compiler {
        cmd.args(["--cpu=35:35", "--as=4294967296:4294967296"]);
    } else {
        cmd.args(["--cpu=4:4", "--as=1073741824:1073741824"]);
    }
    cmd.arg("--");
}

#[cfg(target_os = "linux")]
pub fn compile(rlib: &Path, work: &Path) -> Result<Command, String> {
    // Discover the trusted installed toolchain on the host, never using player
    // source. Bind its real sysroot (not the rustup shim or the user's home).
    let sysroot = match std::env::var_os("FARM_RUST_SYSROOT") {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let output = std::process::Command::new("rustc").args(["--print", "sysroot"])
                .output().map_err(|e| format!("Could not locate Rust toolchain: {e}"))?;
            if !output.status.success() { return Err("Could not locate Rust sysroot.".into()); }
            std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
        }
    }.canonicalize().map_err(|e| format!("Invalid Rust sysroot: {e}"))?;
    let rlib = rlib.canonicalize().map_err(|e| format!("Invalid farm runtime library: {e}"))?;
    let profile = rlib.parent().ok_or("Missing runtime library parent")?;
    let mut cmd = base()?;
    cmd.arg("--ro-bind").arg(sysroot).arg("/toolchain")
        .arg("--ro-bind").arg(&rlib).arg("/libfarm.rlib");
    let deps = profile.join("deps");
    if deps.is_dir() {
        cmd.arg("--ro-bind").arg(deps).arg("/farm-deps");
    } else {
        // Per-package Cargo layouts keep artifacts in build/<crate>/<hash>/out.
        // Expose just the runtime's dependency libraries, never the build tree.
        cmd.args(["--dir", "/farm-deps"]);
        let mut count = 0;
        for name in ["serde", "serde_core", "serde_json", "serde_derive", "itoa", "memchr", "ryu", "zmij"] {
            let Ok(versions) = std::fs::read_dir(profile.join("build").join(name)) else {continue};
            for version in versions.flatten() {
                let Ok(outputs) = std::fs::read_dir(version.path().join("out")) else {continue};
                for file in outputs.flatten() {
                    let file_name = file.file_name();
                    let Some(filename) = file_name.to_str() else {continue};
                    if !filename.starts_with("lib") || !(filename.ends_with(".rlib") || filename.ends_with(".so")) {continue}
                    if !file.file_type().is_ok_and(|t|t.is_file()){continue}
                    cmd.arg("--ro-bind").arg(file.path()).arg(Path::new("/farm-deps").join(filename));
                    count += 1;
                }
            }
        }
        if count == 0 {return Err("Missing farm dependency libraries. Build farm and farm_native together.".into());}
    }
    cmd.arg("--ro-bind").arg(work.join("main.rs")).arg("/main.rs")
        .arg("--bind").arg(work.join("farm_program")).arg("/farm_program")
        .args(["--setenv", "LD_LIBRARY_PATH", "/toolchain/lib"]);
    cmd.args(["--remount-ro", "/"]);
    limit(&mut cmd, true);
    // Linkers may rename their output, so compile in bounded tmpfs, then
    // copy to one precreated, writable host file. No source in shell arguments.
    // Debian's cc symlink goes through /etc/alternatives, outside the sandbox.
    // Select an installed compiler driver without exposing host /etc.
    let linker = ["/usr/bin/gcc", "/usr/bin/clang"].into_iter()
        .find(|path| Path::new(path).is_file())
        .ok_or("Install a C linker driver (gcc or clang).")?;
    cmd.args(["/usr/bin/sh", "-c",
        "set -e; \"$@\"; cat /tmp/farm_program > /farm_program", "farm-compile",
        "/toolchain/bin/rustc", "--sysroot", "/toolchain", "--edition=2021",
        "-C", &format!("linker={linker}"), "-C", "lto=thin", "-C", "opt-level=1", "-C", "debuginfo=0", "--crate-name", "farm_program",
        "--error-format=json", "--extern", "farm=/libfarm.rlib", "-L", "dependency=/farm-deps",
        "-o", "/tmp/farm_program", "/main.rs"]);
    Ok(cmd)
}

#[cfg(target_os = "linux")]
pub fn run(binary: &Path, work: &Path) -> Result<Command, String> {
    let mut cmd = base()?;
    cmd.arg("--ro-bind").arg(binary).arg("/program")
        .arg("--ro-bind").arg(work.join("state.json")).arg("/state.json")
        .arg("--bind").arg(work.join("result.json")).arg("/result.json")
        .args(["--setenv", "FARM_STATE_PATH", "/state.json",
            "--setenv", "FARM_RESULT_PATH", "/result.json"]);
    cmd.args(["--remount-ro", "/"]);
    limit(&mut cmd, false);
    cmd.arg("/program");
    Ok(cmd)
}

#[cfg(not(target_os = "linux"))]
pub fn compile(_: &Path, _: &Path) -> Result<Command, String> {
    Err("Native player-code isolation is not implemented on this platform yet. No unsandboxed execution is allowed.".into())
}
#[cfg(not(target_os = "linux"))]
pub fn run(_: &Path, _: &Path) -> Result<Command, String> {
    Err("Native player-code isolation is not implemented on this platform yet.".into())
}
