//! Safe game-process lifecycle primitives. Never invokes a shell.
use std::{ffi::OsString, path::PathBuf, process::{Child, Command, ExitStatus, Stdio}};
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

pub struct GameProcess { child: Child }

impl GameProcess {
    pub fn start(spec: &ProcessSpec) -> Result<Self, RuntimeError> {
        if !spec.executable.is_file() {
            return Err(RuntimeError::MissingExecutable(spec.executable.clone()));
        }
        if !spec.working_directory.is_dir() {
            return Err(RuntimeError::MissingWorkingDirectory(spec.working_directory.clone()));
        }
        let mut command = Command::new(&spec.executable);
        command.args(&spec.arguments)
            .current_dir(&spec.working_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &spec.environment { command.env(key, value); }
        let child = command.spawn()?;
        tracing::info!(pid = child.id(), "Started game process");
        Ok(Self { child })
    }

    pub fn id(&self) -> u32 { self.child.id() }
    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>, RuntimeError> {
        self.child.try_wait().map_err(RuntimeError::Spawn)
    }
    pub fn terminate(&mut self) -> Result<(), RuntimeError> {
        if self.child.try_wait()?.is_none() { self.child.kill()?; }
        Ok(())
    }
}

impl Drop for GameProcess {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
    }
}
