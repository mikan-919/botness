//! 使い捨て Docker コンテナ。docker CLI を直接叩く。
// ponytail: botness-runner（UDS + NDJSON、Reattach）は未実装。daemon 再起動をまたぐ実行が必要になったら置き換える。

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct Container {
    pub id: String,
}

pub struct ExecResult {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

fn docker(args: &[&str]) -> Result<String, String> {
    let out = Command::new("docker").args(args).output().map_err(|e| format!("docker: {e}"))?;
    if !out.status.success() {
        return Err(format!("docker {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

impl Container {
    /// `workspace` を /workspace にバインドマウントして常駐させる。Drop で破棄する。
    pub fn start(image: &str, workspace: &Path) -> Result<Container, String> {
        let ws = workspace.canonicalize().map_err(|e| format!("{}: {e}", workspace.display()))?;
        let mount = format!("{}:/workspace", ws.display());
        let id = docker(&["run", "-d", "--rm", "--init", "-v", &mount, "-w", "/workspace", image, "sleep", "infinity"])?;
        Ok(Container { id })
    }

    pub fn exec(&self, cmd: &str, timeout_ms: u64) -> Result<ExecResult, String> {
        let secs = format!("{:.3}", timeout_ms as f64 / 1000.0);
        let out = Command::new("docker")
            .args(["exec", "-w", "/workspace", &self.id, "timeout", "-k", "5", &secs, "bash", "-lc", cmd])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("docker exec: {e}"))?;
        let code = out.status.code();
        Ok(ExecResult {
            exit_code: code,
            timed_out: matches!(code, Some(124 | 137)),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    pub fn read_file(&self, path: &str) -> Result<String, String> {
        let out = Command::new("docker")
            .args(["exec", "-w", "/workspace", &self.id, "cat", "--", path])
            .output()
            .map_err(|e| format!("docker exec: {e}"))?;
        if !out.status.success() {
            return Err(format!("not_found: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        String::from_utf8(out.stdout).map_err(|_| "binary_file: not valid UTF-8".into())
    }

    pub fn write_file(&self, path: &str, content: &str) -> Result<(), String> {
        let mut child = Command::new("docker")
            .args(["exec", "-i", "-w", "/workspace", &self.id, "sh", "-c", r#"mkdir -p "$(dirname "$1")" && cat > "$1""#, "sh", path])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("docker exec: {e}"))?;
        child.stdin.take().unwrap().write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("permission_denied: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(())
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-f", &self.id]);
    }
}
