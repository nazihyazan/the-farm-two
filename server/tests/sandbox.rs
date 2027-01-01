//! Runs only when explicitly enabled on a Linux machine with bubblewrap.
//! The integration test fails (rather than skipping) if isolation is unusable.
#![cfg(target_os = "linux")]

use farm::economy;
use farm_server::{LocalRunner, ServerOptions};

#[tokio::test]
#[ignore = "requires bubblewrap, user namespaces and a built libfarm.rlib"]
async fn isolated_runner_works_and_hides_host_data() {
    let runner=LocalRunner::new(ServerOptions::from_env(None));
    let source=r#"
fn main() {
    assert!(std::env::var("HOME").unwrap() == "/tmp");
    assert!(std::fs::read("/etc/passwd").is_err());
    assert!(std::fs::read("/proc/1/root/etc/passwd").is_err());
    println!("sandbox-ok");
}
"#;
    let result=runner.run(source.into(),economy::new_game(0)).await;
    assert_eq!(result["ok"],true,"{result}");
    assert!(result["stdout"].as_str().unwrap_or_default().contains("sandbox-ok"));
    let result=runner.run("fn main() { println!(\"{}\", include_str!(\"/etc/passwd\")); }".into(),economy::new_game(0)).await;
    assert_eq!(result["ok"],false,"compiler followed host path: {result}");
    let result=runner.run("fn main() { loop { println!(\"flood\"); } }".into(),economy::new_game(0)).await;
    assert_eq!(result["ok"],false,"unbounded output was accepted: {result}");
}
