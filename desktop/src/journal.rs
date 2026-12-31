//! What happened, in `logs/launcher.log`: the way to know what a machine that is not at hand does.

use std::{fmt::Display, fs::File, io::Write, path::Path, time::Instant};

pub struct Journal {
    file: Option<File>,
    start: Instant,
}

impl Journal {
    /// It starts again each time. Without the file, only the terminal has it.
    pub fn new(path: &Path) -> Self {
        Self { file: File::create(path).ok(), start: Instant::now() }
    }

    pub fn write(&mut self, what: impl Display) {
        let line = format!("{:9.3}  {what}\n", self.start.elapsed().as_secs_f64());
        eprint!("{line}");
        if let Some(file) = &mut self.file {
            let _ = file.write_all(line.as_bytes());
        }
    }
}
