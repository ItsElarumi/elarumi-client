//! Safe game-process lifecycle primitives. Never invokes a shell.
use std::{
    ffi::OsString,
    io::Read,
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
};
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct ProcessSpec {
    pub executable: PathBuf,
    pub arguments: Vec<OsString>,
    pub working_directory: PathBuf,
    pub environment: Vec<(OsString, OsString)>,
}

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Executable does not exist: {0}")]
    MissingExecutable(PathBuf),
    #[error("Working directory does not exist: {0}")]
    MissingWorkingDirectory(PathBuf),
    #[error("Could not start game process: {0}")]
    Spawn(#[from] std::io::Error),
}

/// Owns a child process. Dropping the owner terminates a still-running child.
pub struct GameProcess {
    child: Child,
}

impl GameProcess {
    pub fn start(spec: &ProcessSpec) -> Result<Self, RuntimeError> {
        if !spec.executable.is_file() {
            return Err(RuntimeError::MissingExecutable(spec.executable.clone()));
        }
        if !spec.working_directory.is_dir() {
            return Err(RuntimeError::MissingWorkingDirectory(spec.working_directory.clone()));
        }

        let mut command = Command::new(&spec.executable);
        command
            .args(&spec.arguments)
            .current_dir(&spec.working_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &spec.environment {
            command.env(key, value);
        }

        let mut child = command.spawn()?;
        let pid = child.id();
        if let Some(stdout) = child.stdout.take() {
            drain_output(stdout, pid, "stdout");
        }
        if let Some(stderr) = child.stderr.take() {
            drain_output(stderr, pid, "stderr");
        }
        tracing::info!(pid, "Started game process");
        Ok(Self { child })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>, RuntimeError> {
        self.child.try_wait().map_err(RuntimeError::Spawn)
    }

    pub fn terminate(&mut self) -> Result<(), RuntimeError> {
        if self.child.try_wait()?.is_none() {
            self.child.kill()?;
        }
        Ok(())
    }
}

fn drain_output<R>(mut stream: R, pid: u32, channel: &'static str)
where
    R: Read + Send + 'static,
{
    // Fixed-size reads prevent a malformed or enormous log line from growing memory.
    thread::Builder::new()
        .name(format!("elarumi-game-{channel}-{pid}"))
        .spawn(move || {
            let mut buffer = [0_u8; 8192];
            loop {
                match stream.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(length) => {
                        // Never echo arbitrary game output into launcher logs: some
                        // third-party launch arguments or mods may contain secrets.
                        tracing::trace!(pid, channel, bytes = length, "Captured game output");
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        tracing::debug!(pid, channel, %error, "Could not read game output");
                        break;
                    }
                }
            }
        })
        .ok();
}

impl Drop for GameProcess {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
    }
}
