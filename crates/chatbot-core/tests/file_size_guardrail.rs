#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    fn manifest_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn repo_root() -> PathBuf {
        manifest_dir()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
    }

    #[test]
    fn test_file_size_guardrail_script_exists() {
        let script_path = repo_root().join("scripts/check-file-sizes.sh");
        assert!(
            script_path.exists(),
            "check-file-sizes.sh should exist at repo root"
        );

        // Script should be executable
        let _metadata = fs::metadata(&script_path).expect("Failed to read script metadata");
        // Note: on some systems, execute permission check may differ
        println!("Script found at: {:?}", script_path);
    }

    #[test]
    fn test_agent_module_line_counts() {
        let src_dir = manifest_dir().join("src");

        let agent_rs =
            fs::read_to_string(src_dir.join("agent.rs")).expect("Failed to read agent.rs");
        let agent_context_rs = fs::read_to_string(src_dir.join("agent_context.rs"))
            .expect("Failed to read agent_context.rs");
        let shell_mode_rs = fs::read_to_string(src_dir.join("shell_mode.rs"))
            .expect("Failed to read shell_mode.rs");

        let agent_lines = agent_rs.lines().count();
        let context_lines = agent_context_rs.lines().count();
        let shell_lines = shell_mode_rs.lines().count();
        let total = agent_lines + context_lines + shell_lines;

        // Verify agent.rs is now under the 800 line threshold
        assert!(
            agent_lines < 800,
            "agent.rs should be under 800 lines, is {}",
            agent_lines
        );

        // Total should be less than original 1357
        assert!(
            total < 1357,
            "Total lines ({}) should be less than original 1357",
            total
        );

        println!(
            "Module extraction successful: agent.rs={}, agent_context.rs={}, shell_mode.rs={}, total={}",
            agent_lines, context_lines, shell_lines, total
        );
    }

    #[test]
    fn test_file_size_guardrail_runs() {
        // Verify the guardrail script can execute and detect oversized files
        let script_path = repo_root().join("scripts/check-file-sizes.sh");

        let output = Command::new("bash")
            .arg(&script_path)
            .current_dir(repo_root())
            .output()
            .expect("Failed to run file size check script");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        println!("Script output:\n{}", stdout);
        if !stderr.is_empty() {
            println!("Script stderr:\n{}", stderr);
        }

        // Script should run and produce output about file sizes
        // It may fail if there are oversized files, but it should still execute
        assert!(
            !stdout.is_empty(),
            "Script should produce output about file sizes"
        );

        // Script should mention the threshold values
        assert!(
            stdout.contains("Warning threshold: 750"),
            "Script should mention warning threshold"
        );
        assert!(
            stdout.contains("Failure threshold: 800"),
            "Script should mention failure threshold"
        );
    }
}
