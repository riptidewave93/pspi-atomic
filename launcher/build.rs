fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-env-changed=BUILD_COMMIT");
    let date = std::process::Command::new("date").args(["-u", "+%Y%m%d.%H%M"]).output().ok().filter(|o| o.status.success());
    let date = date.map_or("nodate".into(), |o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let commit = std::env::var("BUILD_COMMIT").ok().filter(|c| !c.is_empty()).unwrap_or("nogit".into());
    println!("cargo:rustc-env=BUILD_VERSION={date}.{commit}");
}
