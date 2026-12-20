use crate::operation::Phase;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};
use uuid::Uuid;
#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    Success,
    Busy,
    Disconnected,
    Retry,
    Denied,
    Invalid,
    Interrupted,
}
pub fn record(
    file: &Path,
    operation: Uuid,
    stage: Phase,
    outcome: Outcome,
    elapsed_ms: u64,
    limit: u64,
) -> io::Result<()> {
    let line = format!("{operation} {stage:?} {outcome:?} {elapsed_ms}\n");
    if line.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if file.try_exists()? && file.metadata()?.len().saturating_add(line.len() as u64) > limit {
        fs::rename(file, file.with_extension("previous"))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(line.as_bytes())
}
