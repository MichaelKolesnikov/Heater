//! Line-based serial command protocol (shared parser, no allocation).
//!
//! Lines are ASCII, terminated by CR or LF, tokens separated by spaces,
//! case-insensitive. Unknown or malformed input parses to
//! `Command::Unknown`/`Command::ParseError` and must never change actuator
//! state - the binaries only act on concretely parsed commands.
//!
//! Demo commands:  PING STATUS START STOP CLEAR HELP
//!                 SET HEAT|PUMP|FAN <0..=100>
//! Test commands:  READ SCAN TELEMETRY ON|OFF RUNEN ON|OFF TEST OFF
//!                 TEST PUMP|FAN <0..=255> <seconds>
//!                 TEST HEAT <0..=255> <seconds>   (binaries enforce limits)

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Ping,
    Status,
    Start,
    Stop,
    ClearFault,
    Help,
    SetHeat(u8),
    SetPump(u8),
    SetFan(u8),
    Read,
    Scan,
    Reset,
    Telemetry(bool),
    RunEn(bool),
    TestPump(u8, u32),
    TestFan(u8, u32),
    TestHeat(u8, u32),
    TestOff,
    StopAll,
    Unknown,
    ParseError,
}

/// Fixed-size line accumulator fed byte-by-byte from the UART.
pub struct LineReader {
    buf: [u8; 48],
    len: usize,
    overflow: bool,
}

impl LineReader {
    pub fn new() -> Self {
        Self {
            buf: [0; 48],
            len: 0,
            overflow: false,
        }
    }

    /// Feed one received byte. Returns the complete line (without the
    /// terminator) when CR/LF arrives; empty lines are skipped.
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

impl Default for LineReader {
    fn default() -> Self {
        Self::new()
    }
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// Next space-separated token starting at `pos` (ASCII space only).
fn next_token<'a>(line: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    while *pos < line.len() && line[*pos] == b' ' {
        *pos += 1;
    }
    if *pos >= line.len() {
        return None;
    }
    let start = *pos;
    while *pos < line.len() && line[*pos] != b' ' {
        *pos += 1;
    }
    Some(&line[start..*pos])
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

fn parse_percent(token: &[u8]) -> Option<u8> {
    let v = parse_u32(token)?;
    if v > 100 {
        return None;
    }
    Some(v as u8)
}

/// Parse a complete line into a `Command`. Total function: any input maps
/// to some variant, never panics.
pub fn parse(line: &[u8]) -> Command {
    let mut pos = 0usize;
    let Some(first) = next_token(line, &mut pos) else {
        return Command::Unknown;
    };

    if eq_ci(first, b"PING") {
        Command::Ping
    } else if eq_ci(first, b"STATUS") {
        Command::Status
    } else if eq_ci(first, b"START") {
        Command::Start
    } else if eq_ci(first, b"STOP") {
        Command::Stop
    } else if eq_ci(first, b"CLEAR") {
        Command::ClearFault
    } else if eq_ci(first, b"HELP") {
        Command::Help
    } else if eq_ci(first, b"READ") {
        Command::Read
    } else if eq_ci(first, b"SCAN") {
        Command::Scan
    } else if eq_ci(first, b"RESET") {
        Command::Reset
    } else if eq_ci(first, b"STOPALL") {
        Command::StopAll
    } else if eq_ci(first, b"TELEMETRY") {
        match next_token(line, &mut pos) {
            Some(t) if eq_ci(t, b"ON") => Command::Telemetry(true),
            Some(t) if eq_ci(t, b"OFF") => Command::Telemetry(false),
            _ => Command::ParseError,
        }
    } else if eq_ci(first, b"RUNEN") {
        match next_token(line, &mut pos) {
            Some(t) if eq_ci(t, b"ON") => Command::RunEn(true),
            Some(t) if eq_ci(t, b"OFF") => Command::RunEn(false),
            _ => Command::ParseError,
        }
    } else if eq_ci(first, b"SET") {
        let Some(what) = next_token(line, &mut pos) else {
            return Command::ParseError;
        };
        let Some(val) = next_token(line, &mut pos) else {
            return Command::ParseError;
        };
        let Some(pct) = parse_percent(val) else {
            return Command::ParseError;
        };
        if eq_ci(what, b"HEAT") {
            Command::SetHeat(pct)
        } else if eq_ci(what, b"PUMP") {
            Command::SetPump(pct)
        } else if eq_ci(what, b"FAN") {
            Command::SetFan(pct)
        } else {
            Command::Unknown
        }
    } else if eq_ci(first, b"TEST") {
        let Some(what) = next_token(line, &mut pos) else {
            return Command::ParseError;
        };
        if eq_ci(what, b"OFF") {
            return Command::TestOff;
        }
        let (Some(duty_tok), Some(secs_tok)) =
            (next_token(line, &mut pos), next_token(line, &mut pos))
        else {
            return Command::ParseError;
        };
        let (Some(duty), Some(secs)) = (parse_u32(duty_tok), parse_u32(secs_tok)) else {
            return Command::ParseError;
        };
        if duty > 255 {
            return Command::ParseError;
        }
        if eq_ci(what, b"PUMP") {
            Command::TestPump(duty as u8, secs)
        } else if eq_ci(what, b"FAN") {
            Command::TestFan(duty as u8, secs)
        } else if eq_ci(what, b"HEAT") {
            Command::TestHeat(duty as u8, secs)
        } else {
            Command::Unknown
        }
    } else {
        Command::Unknown
    }
}
