//! Minimal local serial protocol for this test crate (trimmed copy of
//! thermal-core's parser: only the commands this firmware implements).
//! Lines are ASCII, CR/LF terminated, case-insensitive.
//! Malformed numeric arguments parse to `Unknown` (no state change).

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Ping,
    Help,
    Status,
    TestPump(u8, u32),
    TestFan(u8, u32),
    TestOff,
    Unknown,
}

/// Fixed-size line accumulator fed byte-by-byte from the UART.
pub struct LineReader {
    buf: [u8; 40],
    len: usize,
    overflow: bool,
}

impl LineReader {
    pub fn new() -> Self {
        Self {
            buf: [0; 40],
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

/// First four space-separated tokens of the line.
fn tokens(line: &[u8]) -> [&[u8]; 4] {
    let mut out: [&[u8]; 4] = [b"", b"", b"", b""];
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

fn parse_u32(token: &[u8]) -> Option<u32> {
    if token.is_empty() || token.len() > 9 {
        return None;
    }
    let mut v: u32 = 0;
    for &c in token {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as u32;
    }
    Some(v)
}

pub fn parse(line: &[u8]) -> Command {
    let [first, second, third, fourth] = tokens(line);
    if eq_ci(first, b"PING") {
        Command::Ping
    } else if eq_ci(first, b"HELP") {
        Command::Help
    } else if eq_ci(first, b"STATUS") {
        Command::Status
    } else if eq_ci(first, b"TEST") && eq_ci(second, b"OFF") {
        Command::TestOff
    } else if eq_ci(first, b"TEST") && (eq_ci(second, b"PUMP") || eq_ci(second, b"FAN")) {
        let (Some(duty), Some(secs)) = (parse_u32(third), parse_u32(fourth)) else {
            return Command::Unknown;
        };
        if duty > 255 {
            return Command::Unknown;
        }
        if eq_ci(second, b"PUMP") {
            Command::TestPump(duty as u8, secs)
        } else {
            Command::TestFan(duty as u8, secs)
        }
    } else {
        Command::Unknown
    }
}
