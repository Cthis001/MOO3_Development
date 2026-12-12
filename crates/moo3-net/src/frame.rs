//! Frames: a `u32` length (little-endian) of what follows, a `u16` message
//! type, then the body. Bodies are at most 1 MiB, or 64 MiB for a save.

use crate::conn::NetError;
use crate::message::{max_body, Message};
use std::io::{Read, Write};

/// Write one message as a frame.
pub fn write(out: &mut impl Write, m: &Message) -> Result<(), NetError> {
    let body = m.encode_body();
    let kind = m.kind();
    if body.len() > max_body(kind) {
        return Err(NetError::TooLarge {
            kind,
            len: body.len(),
        });
    }
    let mut frame = Vec::with_capacity(6 + body.len());
    frame.extend(((body.len() + 2) as u32).to_le_bytes());
    frame.extend(kind.to_le_bytes());
    frame.extend(body);
    out.write_all(&frame)?;
    out.flush()?;
    Ok(())
}

/// Read one frame and decode it. The size is checked against the message
/// type's limit before the body is read.
pub fn read(input: &mut impl Read) -> Result<Message, NetError> {
    let mut head = [0; 6];
    input.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    let kind = u16::from_le_bytes([head[4], head[5]]);
    let Some(body_len) = len.checked_sub(2) else {
        return Err(NetError::Malformed(format!("frame length {len}")));
    };
    if body_len > max_body(kind) {
        return Err(NetError::TooLarge {
            kind,
            len: body_len,
        });
    }
    let mut body = vec![0; body_len];
    input.read_exact(&mut body)?;
    Ok(Message::decode_body(kind, &body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_sizes_are_checked() {
        let mut buf = Vec::new();
        write(&mut buf, &Message::Heartbeat { seq: 5 }).unwrap();
        write(&mut buf, &Message::TurnOk { turn: 2 }).unwrap();
        assert_eq!(&buf[..6], &[6, 0, 0, 0, 17, 0]);
        let mut r = &buf[..];
        assert_eq!(read(&mut r).unwrap(), Message::Heartbeat { seq: 5 });
        assert_eq!(read(&mut r).unwrap(), Message::TurnOk { turn: 2 });
        assert!(matches!(read(&mut r), Err(NetError::Io(_))));
        // A frame claiming more than the limit is refused unread.
        let mut big = Vec::new();
        big.extend(((2 + (1 << 20) + 1) as u32).to_le_bytes());
        big.extend(17u16.to_le_bytes());
        assert!(matches!(
            read(&mut &big[..]),
            Err(NetError::TooLarge { .. })
        ));
        let short = [1u8, 0, 0, 0, 17, 0];
        assert!(matches!(read(&mut &short[..]), Err(NetError::Malformed(_))));
    }
}
