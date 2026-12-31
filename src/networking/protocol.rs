//! Version-independent building blocks of the Java Edition protocol.
//! Login and play packets (Phase 4) get their own module per game version.

use std::io::{self, Read, Write};

/// Upper bound for one status packet, so a hostile server cannot exhaust memory.
const MAX_PACKET: i32 = 2 * 1024 * 1024;

pub fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

pub fn write_var_int(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    while rest >= 0x80 {
        out.push((rest as u8 & 0x7F) | 0x80);
        rest >>= 7;
    }
    out.push(rest as u8);
}

pub fn read_var_int(input: &mut impl Read) -> io::Result<i32> {
    let mut value = 0u32;
    for index in 0..5 {
        let mut byte = [0u8];
        input.read_exact(&mut byte)?;
        value |= u32::from(byte[0] & 0x7F) << (7 * index);
        if byte[0] & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(invalid("VarInt is too long"))
}

pub fn write_string(out: &mut Vec<u8>, text: &str) {
    write_var_int(out, text.len() as i32);
    out.extend_from_slice(text.as_bytes());
}

pub fn read_string(input: &mut &[u8]) -> io::Result<String> {
    let length = usize::try_from(read_var_int(input)?).map_err(|_| invalid("negative length"))?;
    let (bytes, rest) = input
        .split_at_checked(length)
        .ok_or_else(|| invalid("string too short"))?;
    *input = rest;
    String::from_utf8(bytes.to_vec()).map_err(|_| invalid("string is not UTF-8"))
}

/// Uncompressed frame: length, packet id, body.
pub fn write_packet(output: &mut impl Write, id: i32, body: &[u8]) -> io::Result<()> {
    let mut data = Vec::with_capacity(body.len() + 5);
    write_var_int(&mut data, id);
    data.extend_from_slice(body);
    let mut frame = Vec::with_capacity(data.len() + 5);
    write_var_int(&mut frame, data.len() as i32);
    frame.extend_from_slice(&data);
    output.write_all(&frame)
}

pub fn read_packet(input: &mut impl Read) -> io::Result<(i32, Vec<u8>)> {
    let length = read_var_int(input)?;
    if !(1..=MAX_PACKET).contains(&length) {
        return Err(invalid("invalid packet length"));
    }
    let mut data = vec![0; length as usize];
    input.read_exact(&mut data)?;
    let mut rest = data.as_slice();
    let id = read_var_int(&mut rest)?;
    Ok((id, rest.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn var_int_matches_documented_bytes() {
        for (value, bytes) in [
            (0, vec![0x00]),
            (127, vec![0x7F]),
            (128, vec![0x80, 0x01]),
            (25565, vec![0xDD, 0xC7, 0x01]),
            (-1, vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F]),
        ] {
            let mut out = Vec::new();
            write_var_int(&mut out, value);
            assert_eq!(out, bytes);
            assert_eq!(read_var_int(&mut out.as_slice()).unwrap(), value);
        }
    }

    #[test]
    fn packet_round_trip_and_bad_input() {
        let mut wire = Vec::new();
        write_packet(&mut wire, 1, b"abc").unwrap();
        assert_eq!(
            read_packet(&mut wire.as_slice()).unwrap(),
            (1, b"abc".to_vec())
        );
        assert!(read_packet(&mut [0xFF_u8; 6].as_slice()).is_err());
        assert!(read_packet(&mut [0x00_u8].as_slice()).is_err());
        assert!(read_string(&mut [5_u8, b'a'].as_slice()).is_err());
    }
}
