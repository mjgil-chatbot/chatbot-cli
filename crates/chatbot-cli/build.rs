use std::env;
use std::process::Command;

fn get_git_rev() -> String {
    match env::var("GIT_REV") {
        Ok(v) => v,
        Err(_) => match Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .output()
        {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            _ => "dev".to_string(),
        },
    }
}

fn main() {
    let git_rev = get_git_rev();

    println!("cargo:rustc-env=GIT_REV={}", git_rev);
    println!("cargo:rerun-if-changed=.git");
}
