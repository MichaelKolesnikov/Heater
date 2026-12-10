//! Minimal local serial protocol for this test crate (trimmed copy of
//! thermal-core's parser: only the commands this firmware implements).
//! Lines are ASCII, CR/LF terminated, case-insensitive.

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Ping,
    Help,
    Read,
    RunEn(bool),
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

/// Space-separated tokens of the line, in order (at most 2 are needed here).
fn tokens(line: &[u8]) -> [&[u8]; 2] {
    let mut out: [&[u8]; 2] = [b"", b""];
    let mut pos = 0;
    for slot in out.iter_mut() {
        while pos < line.len() && line[pos] == b' ' {
            pos += 1;
        }
        let start = pos;
        while pos < line.len() && line[pos] != b' ' {
            pos += 1;
        }
        *slot = &line[start..pos];
        if pos >= line.len() {
            break;
        }
    }
    out
}

pub fn parse(line: &[u8]) -> Command {
    let [first, second] = tokens(line);
    if eq_ci(first, b"PING") {
        Command::Ping
    } else if eq_ci(first, b"HELP") {
        Command::Help
    } else if eq_ci(first, b"READ") {
        Command::Read
    } else if eq_ci(first, b"RUNEN") && eq_ci(second, b"ON") {
        Command::RunEn(true)
    } else if eq_ci(first, b"RUNEN") && eq_ci(second, b"OFF") {
        Command::RunEn(false)
    } else {
        Command::Unknown
    }
}
