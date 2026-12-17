//! Minimal local serial protocol for this test crate (trimmed copy of
//! thermal-core's parser: only the commands this firmware implements).
//! Lines are ASCII, CR/LF terminated, case-insensitive.

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Ping,
    Help,
    Read,
    Unknown,
}

/// Fixed-size line accumulator fed byte-by-byte from the UART.
pub struct LineReader {
    buf: [u8; 32],
    len: usize,
    overflow: bool,
}

impl LineReader {
    pub fn new() -> Self {
        Self {
            buf: [0; 32],
            len: 0,
            overflow: false,
        }
    }

    /// Feed one byte; returns the line (without terminator) on CR/LF.
    pub fn push(&mut self, byte: u8) -> Option<&[u8]> {
        if byte == b'\n' || byte == b'\r' {
            if self.overflow || self.len == 0 {
                self.len = 0;
                self.overflow = false;
                return None;
            }
            let n = self.len;
            self.len = 0;
            Some(&self.buf[..n])
        } else if self.len < self.buf.len() {
            self.buf[self.len] = byte;
            self.len += 1;
            None
        } else {
            self.overflow = true;
            None
        }
    }
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

pub fn parse(line: &[u8]) -> Command {
    let line = line.trim_ascii();
    if eq_ci(line, b"PING") {
        Command::Ping
    } else if eq_ci(line, b"HELP") {
        Command::Help
    } else if eq_ci(line, b"READ") {
        Command::Read
    } else {
        Command::Unknown
    }
}
