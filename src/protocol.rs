//! Pure-Rust wire codec for the Mindustry (Arcnet) network protocol.
//!
//! Verified against official Mindustry build 160:
//!   TCP: [u16 big-endian length][serialized object]
//!   UDP: one serialized object per datagram (no length prefix)
//!   object := [byte id][u16 rawLen][byte compressed][payload]
//!     id == 0xFE -> framework: [byte subtype] + args
//!     compressed == 0 -> raw payload; == 1 -> LZ4 block (decompress only)
//!   Fields use Java Writes (big-endian DataOutput) and TypeIO.writeString
//!   (presence byte + writeUTF = modified UTF-8 with 2-byte length prefix).

use crate::packet_ids::*;

#[derive(Debug, Clone)]
pub struct CodecError(pub String);

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ---------------------------------------------------------------------------
// Java modified UTF-8
// ---------------------------------------------------------------------------

pub fn encode_mutf8(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 4);
    for ch in text.chars() {
        let cp = ch as u32;
        if cp == 0 {
            out.extend_from_slice(&[0xC0, 0x80]);
        } else if cp <= 0x7F {
            out.push(cp as u8);
        } else if cp <= 0x7FF {
            out.push(0xC0 | (cp >> 6) as u8);
            out.push(0x80 | (cp & 0x3F) as u8);
        } else if cp <= 0xFFFF {
            out.push(0xE0 | (cp >> 12) as u8);
            out.push(0x80 | ((cp >> 6) & 0x3F) as u8);
            out.push(0x80 | (cp & 0x3F) as u8);
        } else {
            let c = cp - 0x10000;
            let hi = 0xD800 + (c >> 10);
            let lo = 0xDC00 + (c & 0x3FF);
            for surrogate in [hi, lo] {
                out.push(0xE0 | (surrogate >> 12) as u8);
                out.push(0x80 | ((surrogate >> 6) & 0x3F) as u8);
                out.push(0x80 | (surrogate & 0x3F) as u8);
            }
        }
    }
    out
}

pub fn decode_mutf8(data: &[u8]) -> Result<String, CodecError> {
    let mut out = String::new();
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
        } else if b & 0xE0 == 0xC0 {
            if i + 1 >= data.len() {
                return Err(CodecError("truncated modified UTF-8".into()));
            }
            let cp = (((b & 0x1F) as u32) << 6) | ((data[i + 1] & 0x3F) as u32);
            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
            i += 2;
        } else if b & 0xF0 == 0xE0 {
            if i + 2 >= data.len() {
                return Err(CodecError("truncated modified UTF-8".into()));
            }
            let mut cp = (((b & 0x0F) as u32) << 12)
                | (((data[i + 1] & 0x3F) as u32) << 6)
                | ((data[i + 2] & 0x3F) as u32);
            i += 3;
            if (0xD800..=0xDBFF).contains(&cp) {
                if i + 2 >= data.len() || data[i] & 0xF0 != 0xE0 {
                    return Err(CodecError("unpaired high surrogate".into()));
                }
                let lo = (((data[i] & 0x0F) as u32) << 12)
                    | (((data[i + 1] & 0x3F) as u32) << 6)
                    | ((data[i + 2] & 0x3F) as u32);
                if !(0xDC00..=0xDFFF).contains(&lo) {
                    return Err(CodecError("invalid low surrogate".into()));
                }
                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                i += 3;
            }
            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
        } else {
            return Err(CodecError(format!("invalid UTF lead byte {:02x}", b)));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Writes / Reads (big-endian)
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Writes(Vec<u8>);

impl Writes {
    pub fn new() -> Self { Self(Vec::new()) }
    pub fn b(&mut self, v: u8) -> &mut Self { self.0.push(v); self }
    pub fn bool(&mut self, v: bool) -> &mut Self { self.b(if v { 1 } else { 0 }) }
    pub fn s(&mut self, v: i16) -> &mut Self { self.0.extend_from_slice(&v.to_be_bytes()); self }
    pub fn i(&mut self, v: i32) -> &mut Self { self.0.extend_from_slice(&v.to_be_bytes()); self }
    pub fn l(&mut self, v: i64) -> &mut Self { self.0.extend_from_slice(&v.to_be_bytes()); self }
    pub fn f(&mut self, v: f32) -> &mut Self { self.0.extend_from_slice(&v.to_be_bytes()); self }
    pub fn bytes_raw(&mut self, v: &[u8]) -> &mut Self { self.0.extend_from_slice(v); self }
    pub fn utf(&mut self, text: &str) -> &mut Self {
        let enc = encode_mutf8(text);
        self.s(enc.len() as i16);
        self.bytes_raw(&enc)
    }
    pub fn type_string(&mut self, text: Option<&str>) -> &mut Self {
        match text {
            None => self.b(0),
            Some(s) => { self.b(1); self.utf(s) }
        }
    }
    pub fn result(self) -> Vec<u8> { self.0 }
}

pub struct Reads<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> Reads<'a> {
    pub fn new(data: &'a [u8]) -> Self { Self { data, pos: 0 } }
    pub fn remaining(&self) -> usize { self.data.len() - self.pos }
    fn need(&self, n: usize) -> Result<(), CodecError> {
        if self.remaining() < n {
            Err(CodecError(format!("buffer underflow: need {}, have {}", n, self.remaining())))
        } else {
            Ok(())
        }
    }
    pub fn b(&mut self) -> Result<u8, CodecError> {
        self.need(1)?;
        let v = self.data[self.pos]; self.pos += 1; Ok(v)
    }
    pub fn bool(&mut self) -> Result<bool, CodecError> { Ok(self.b()? != 0) }
    /// Unsigned byte (Java readUnsignedByte semantics; same wire byte).
    pub fn ub(&mut self) -> Result<u8, CodecError> { self.b() }
    pub fn s(&mut self) -> Result<i16, CodecError> {
        self.need(2)?;
        let v = i16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2; Ok(v)
    }
    pub fn i(&mut self) -> Result<i32, CodecError> {
        self.need(4)?;
        let v = i32::from_be_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4; Ok(v)
    }
    pub fn l(&mut self) -> Result<i64, CodecError> {
        self.need(8)?;
        let v = i64::from_be_bytes(self.data[self.pos..self.pos + 8].try_into().unwrap());
        self.pos += 8; Ok(v)
    }
    pub fn f(&mut self) -> Result<f32, CodecError> {
        self.need(4)?;
        let v = f32::from_be_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4; Ok(v)
    }
    pub fn bytes_raw(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        self.need(n)?;
        let v = &self.data[self.pos..self.pos + n]; self.pos += n; Ok(v)
    }
    pub fn utf(&mut self) -> Result<String, CodecError> {
        let len = self.s()?;
        if len < 0 { return Err(CodecError("invalid UTF length".into())); }
        decode_mutf8(self.bytes_raw(len as usize)?)
    }
    pub fn type_string(&mut self) -> Result<Option<String>, CodecError> {
        if self.b()? == 0 { Ok(None) } else { Ok(Some(self.utf()?)) }
    }
}

// ---------------------------------------------------------------------------
// Framework messages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FrameworkMessage {
    pub kind: u8,
    pub connection_id: Option<i32>,
    pub ping_id: Option<i32>,
    pub ping_reply: bool,
}

impl FrameworkMessage {
    pub fn new(kind: u8) -> Self {
        Self { kind, connection_id: None, ping_id: None, ping_reply: false }
    }
    pub fn register(kind: u8, id: i32) -> Self {
        let mut m = Self::new(kind); m.connection_id = Some(id); m
    }
    pub fn ping(id: i32, reply: bool) -> Self {
        let mut m = Self::new(FW_PING); m.ping_id = Some(id); m.ping_reply = reply; m
    }
}

pub fn encode_framework(msg: &FrameworkMessage) -> Vec<u8> {
    let mut w = Writes::new();
    w.b(msg.kind);
    match msg.kind {
        FW_PING => { w.i(msg.ping_id.unwrap_or(0)); w.b(if msg.ping_reply { 1 } else { 0 }); }
        FW_REGISTER_UDP | FW_REGISTER_TCP => { w.i(msg.connection_id.unwrap_or(0)); }
        _ => {}
    }
    w.result()
}

pub fn decode_framework(data: &[u8]) -> Result<FrameworkMessage, CodecError> {
    let mut r = Reads::new(data);
    let kind = r.b()?;
    match kind {
        FW_PING => {
            let id = r.i()?;
            let reply = r.b()? != 0;
            Ok(FrameworkMessage::ping(id, reply))
        }
        FW_REGISTER_UDP | FW_REGISTER_TCP => {
            // Server's RegisterUDP ack over TCP has no int field.
            let id = if r.remaining() >= 4 { Some(r.i()?) } else { None };
            Ok(FrameworkMessage { kind, connection_id: id, ..FrameworkMessage::new(kind) })
        }
        FW_DISCOVER_HOST | FW_KEEPALIVE => Ok(FrameworkMessage::new(kind)),
        _ => Err(CodecError(format!("unknown framework type {}", kind))),
    }
}

// ---------------------------------------------------------------------------
// Packets and framing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Packet {
    pub pid: u8,
    pub payload: Vec<u8>,
}

impl Packet {
    pub fn is_framework(&self) -> bool { self.pid == FRAMEWORK_MARKER }
    pub fn name(&self) -> String { packet_name(self.pid) }
}

pub fn encode_packet(pid: u8, payload: &[u8]) -> Result<Vec<u8>, CodecError> {
    if payload.len() > 0xFFFF {
        return Err(CodecError("packet payload too large".into()));
    }
    let mut out = Vec::with_capacity(payload.len() + 4);
    out.push(pid);
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.push(0); // never compress outgoing packets
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn decode_packet(body: &[u8]) -> Result<Packet, CodecError> {
    if body.is_empty() { return Err(CodecError("empty packet".into())); }
    let pid = body[0];
    if pid == FRAMEWORK_MARKER {
        return Ok(Packet { pid, payload: body[1..].to_vec() });
    }
    if body.len() < 4 { return Err(CodecError("packet too short".into())); }
    let raw_len = u16::from_be_bytes([body[1], body[2]]) as usize;
    let compressed = body[3];
    let data = &body[4..];
    let payload = match compressed {
        0 => {
            if data.len() < raw_len {
                return Err(CodecError("payload length mismatch".into()));
            }
            data[..raw_len].to_vec()
        }
        1 => lz4_decompress_safe(data, raw_len)?,
        _ => return Err(CodecError(format!("unknown compression {}", compressed))),
    };
    Ok(Packet { pid, payload })
}

/// Pure-Rust LZ4 block decompressor (no dependency).
pub fn lz4_decompress_safe(src: &[u8], expected: usize) -> Result<Vec<u8>, CodecError> {
    let mut out = Vec::with_capacity(expected);
    let mut i = 0;
    while i < src.len() {
        let token = src[i]; i += 1;
        let mut lit_len = (token >> 4) as usize;
        if lit_len == 15 {
            loop {
                if i >= src.len() { return Err(CodecError("LZ4 literal overflow".into())); }
                let add = src[i] as usize; i += 1;
                lit_len = lit_len.saturating_add(add);
                if add != 255 { break; }
            }
        }
        if i + lit_len > src.len() { return Err(CodecError("LZ4 literal overflow".into())); }
        out.extend_from_slice(&src[i..i + lit_len]);
        i += lit_len;
        if i >= src.len() { break; }
        if i + 2 > src.len() { return Err(CodecError("LZ4 truncated offset".into())); }
        let offset = src[i] as usize | ((src[i + 1] as usize) << 8);
        i += 2;
        if offset == 0 || offset > out.len() {
            return Err(CodecError("LZ4 invalid offset".into()));
        }
        let mut match_len = (token & 0x0F) as usize;
        if match_len == 15 {
            loop {
                if i >= src.len() { return Err(CodecError("LZ4 match overflow".into())); }
                let add = src[i] as usize; i += 1;
                match_len = match_len.saturating_add(add);
                if add != 255 { break; }
            }
        }
        match_len += 4;
        let start = out.len() - offset;
        for _ in 0..match_len {
            let b = out[start];
            out.push(b);
        }
    }
    if out.len() != expected {
        return Err(CodecError(format!("LZ4 size {} != {}", out.len(), expected)));
    }
    Ok(out)
}

pub fn tcp_frame(body: &[u8]) -> Result<Vec<u8>, CodecError> {
    if body.len() > 0xFFFF { return Err(CodecError("TCP frame too large".into())); }
    let mut v = Vec::with_capacity(body.len() + 2);
    v.extend_from_slice(&(body.len() as u16).to_be_bytes());
    v.extend_from_slice(body);
    Ok(v)
}

pub struct TcpFrameReader {
    buffer: Vec<u8>,
}

impl TcpFrameReader {
    pub fn new() -> Self { Self { buffer: Vec::new() } }
    pub fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        self.buffer.extend_from_slice(data);
        let mut frames = Vec::new();
        loop {
            if self.buffer.len() < 2 { break; }
            let len = ((self.buffer[0] as usize) << 8) | self.buffer[1] as usize;
            if self.buffer.len() < 2 + len { break; }
            frames.push(self.buffer[2..2 + len].to_vec());
            self.buffer.drain(0..2 + len);
        }
        frames
    }
}

// ---------------------------------------------------------------------------
// Outgoing packet builders
// ---------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB88320 } else { crc >> 1 };
        }
    }
    !crc
}

fn decode_base64(s: &str) -> Result<Vec<u8>, CodecError> {
    // Minimal Base64 decoder (standard alphabet, with padding).
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62), b'/' => Some(63), _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &c in bytes {
        if c == b'=' || c == b'\r' || c == b'\n' { continue; }
        let v = val(c).ok_or_else(|| CodecError("invalid base64".into()))? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

pub fn build_connect_packet(
    name: &str, uuid_b64: &str, usid: &str, locale: &str,
    version_type: &str, build: i32, color: i32, mobile: bool, mods: &[String],
) -> Result<Vec<u8>, CodecError> {
    let uuid_bytes = decode_base64(uuid_b64)?;
    if uuid_bytes.len() != 16 {
        return Err(CodecError("uuid must be 16 bytes".into()));
    }
    let crc = crc32(&uuid_bytes) as i64;
    let mut w = Writes::new();
    w.i(build);
    w.type_string(Some(version_type));
    w.type_string(Some(name));
    w.type_string(Some(locale));
    w.type_string(Some(usid));
    w.bytes_raw(&uuid_bytes);
    // CRC removed: server ConnectPacket.read() does not consume it
    let _ = crc;
    w.b(if mobile { 1 } else { 0 });
    w.i(color);
    w.b(mods.len() as u8);
    for m in mods { w.type_string(Some(m)); }
    Ok(w.result())
}

pub fn build_chat_packet(message: &str) -> Vec<u8> {
    let mut w = Writes::new(); w.type_string(Some(message)); w.result()
}

pub fn build_ping(time_ms: i64) -> Vec<u8> {
    let mut w = Writes::new(); w.l(time_ms); w.result()
}

pub fn build_client_packet(kind: &str, contents: &str, reliable: bool) -> (u8, Vec<u8>) {
    let pid = packet_id(if reliable {
        "ClientPacketReliableCallPacket"
    } else {
        "ClientPacketUnreliableCallPacket"
    }).unwrap();
    let mut w = Writes::new();
    w.type_string(Some(kind));
    w.type_string(Some(contents));
    (pid, w.result())
}

pub fn build_unit_control(
    snapshot_id: i32,
    x: f32, y: f32, pointer_x: f32, pointer_y: f32,
    rotation: f32, base_rotation: f32, x_velocity: f32, y_velocity: f32,
    shooting: bool, boosting: bool,
    plans: &[(i32, i32, i32, i16, i32)],
) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(snapshot_id);    // snapshotID (must increase; server drops older ones)
    w.i(0);              // unitID
    w.bool(false);       // dead
    w.f(x).f(y);
    w.f(pointer_x).f(pointer_y);
    w.f(rotation).f(base_rotation);
    w.f(x_velocity).f(y_velocity);
    w.i(-1);             // mining tile = null
    w.bool(boosting).bool(shooting).bool(false).bool(false);
    w.s(-1);             // selectedBlock = null
    w.i(0);              // selectedRotation
    if plans.is_empty() {
        w.i(-1);          // null queue
    } else {
        w.i(plans.len() as i32);
        for &(px, py, rot, block, config) in plans {
            // TypeIO.writePlan: b(breaking) + i(Point2.pack(x,y)) + if !breaking:
            // s(blockId), b(rotation), b(hasConfig=1), writeObject(config).
            w.b(0);                       // breaking = false
            w.i(pack_point(px, py));      // Point2.pack
            w.s(block);
            w.b(rot as u8);
            w.b(1);                       // hasConfig
            // config i32: writeObject(Integer) = b(1) + i(value).
            // i32::MIN is the sentinel for a null config.
            if config == i32::MIN {
                w.b(0);
            } else {
                w.b(1);
                w.i(config);
            }
        }
    }
    w.f(0.0).f(0.0).f(0.0).f(0.0); // view rect
    (packet_id("ClientSnapshotCallPacket").unwrap(), w.result())
}

// ---------------------------------------------------------------------------
// Inbound decoders
// ---------------------------------------------------------------------------

pub fn decode_chat(payload: &[u8]) -> Option<String> {
    Reads::new(payload).type_string().ok().flatten()
}

pub fn decode_kick(payload: &[u8]) -> String {
    Reads::new(payload).type_string().ok().flatten()
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn decode_ping_response(payload: &[u8]) -> Option<i64> {
    Reads::new(payload).l().ok()
}

pub fn describe_packet(packet: &Packet) -> String {
    if packet.is_framework() {
        let kind = packet.payload.first().copied().unwrap_or(0xFF);
        let name = match kind {
            FW_PING => "Ping", FW_DISCOVER_HOST => "DiscoverHost",
            FW_KEEPALIVE => "KeepAlive", FW_REGISTER_UDP => "RegisterUDP",
            FW_REGISTER_TCP => "RegisterTCP", _ => "Unknown",
        };
        return format!("Framework({})", name);
    }
    let name = packet.name();
    if name == "SendMessageCallPacket" || name == "SendMessageCallPacket2" {
        if let Some(t) = decode_chat(&packet.payload) {
            return format!("{}: {:?}", name, t);
        }
    }
    if name == "KickCallPacket" || name == "KickCallPacket2" {
        return format!("{}: {:?}", name, decode_kick(&packet.payload));
    }
    format!("{} ({} bytes)", name, packet.payload.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutf8_roundtrip() {
        for s in ["hello", "中文", "🎉", "café", "a\u{0000}b"] {
            assert_eq!(decode_mutf8(&encode_mutf8(s)).unwrap(), s);
        }
    }

    #[test]
    fn writes_reads() {
        let mut w = Writes::new();
        w.b(0xFF).bool(true).s(-2).i(-123456).l(1234567890123).f(1.5);
        let data = w.result();
        let mut r = Reads::new(&data);
        assert_eq!(r.b().unwrap(), 0xFF);
        assert!(r.bool().unwrap());
        assert_eq!(r.s().unwrap(), -2);
        assert_eq!(r.i().unwrap(), -123456);
        assert_eq!(r.l().unwrap(), 1234567890123);
        assert_eq!(r.f().unwrap(), 1.5);
    }

    #[test]
    fn packet_roundtrip() {
        let payload = build_chat_packet("hello 世界");
        let body = encode_packet(ID_SEND_CHAT, &payload).unwrap();
        let p = decode_packet(&body).unwrap();
        assert_eq!(p.pid, ID_SEND_CHAT);
        assert_eq!(decode_chat(&p.payload).unwrap(), "hello 世界");
    }

    #[test]
    fn framework_ack() {
        let p = decode_packet(&[FRAMEWORK_MARKER, FW_REGISTER_UDP]).unwrap();
        let fw = decode_framework(&p.payload).unwrap();
        assert_eq!(fw.kind, FW_REGISTER_UDP);
        assert_eq!(fw.connection_id, None);
    }

    #[test]
    fn connect_packet() {
        let uuid = base64_encode(&(0..16u8).collect::<Vec<_>>());
        let payload = build_connect_packet("Bot", &uuid, "usid", "zh_CN", "official",
                                           160, -1, false, &[]).unwrap();
        let mut r = Reads::new(&payload);
        assert_eq!(r.i().unwrap(), 160);
        assert_eq!(r.type_string().unwrap().unwrap(), "official");
        assert_eq!(r.type_string().unwrap().unwrap(), "Bot");
        assert_eq!(r.type_string().unwrap().unwrap(), "zh_CN");
        assert_eq!(r.type_string().unwrap().unwrap(), "usid");
        assert_eq!(r.bytes_raw(16).unwrap(), &(0..16u8).collect::<Vec<_>>()[..]);
        // Java ConnectPacket.read() does NOT consume the CRC that write() emits.
        // Our client follows read() exactly: mobile byte + color + mods count.
        assert_eq!(r.b().unwrap(), 0);            // mobile = false
        assert_eq!(r.i().unwrap(), -1);           // color
        assert_eq!(r.b().unwrap(), 0);            // mods count
    }

    fn base64_encode(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        let mut i = 0;
        while i < data.len() {
            let a = data[i] as u32;
            let b = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
            let c = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
            let n = (a << 16) | (b << 8) | c;
            out.push(T[((n >> 18) & 63) as usize] as char);
            out.push(T[((n >> 12) & 63) as usize] as char);
            out.push(if i + 1 < data.len() { T[((n >> 6) & 63) as usize] as char } else { '=' });
            out.push(if i + 2 < data.len() { T[(n & 63) as usize] as char } else { '=' });
            i += 3;
        }
        out
    }

    #[test]
    fn lz4_simple() {
        // token 0x13: 1 literal 'a', match length 4+3=7, offset 1.
        let out = lz4_decompress_safe(&[0x13, b'a', 0x01, 0x00], 8).unwrap();
        assert_eq!(out, b"aaaaaaaa");
    }

    #[test]
    fn unit_control_fields() {
        let (id, payload) = build_unit_control(42, 1.0, 2.0, 3.0, 4.0, 0.0, 0.0,
                                                0.0, 0.0, false, false, &[]);
        assert_eq!(id, 29);
        let mut r = Reads::new(&payload);
        assert_eq!(r.i().unwrap(), 42);
        assert_eq!(r.i().unwrap(), 0);
    }
}

// ---------------------------------------------------------------------------
// Control packet builders (client -> server; the `player` field is omitted
// because TypeIO.writeEntity only writes it when Net.server() == true)
// ---------------------------------------------------------------------------

fn pid(name: &str) -> u8 {
    crate::packet_ids::packet_id(name).unwrap_or_else(|| panic!("missing packet {}", name))
}

/// writeInts: s count + i each
fn put_ints(w: &mut Writes, ids: &[i32]) {
    w.s(ids.len() as i16);
    for &id in ids { w.i(id); }
}

/// UnitControlCallPacket: writeUnit(unit) — b kind, i id
/// kind: 0 = null, 2 = regular unit id, 1 = block-unit (tile pos)
pub fn build_unit_control_select(unit_id: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(2);
    w.i(unit_id);
    (pid("UnitControlCallPacket"), w.result())
}

/// Clear possession (unitControl with null unit)
pub fn build_unit_control_clear() -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(0);
    w.i(0);
    (pid("UnitControlCallPacket"), w.result())
}

/// UnitBuildingControlSelectCallPacket: unit + building
pub fn build_building_control_select(unit_id: i32, build_pos: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(2); w.i(unit_id);      // unit
    w.i(build_pos);            // building pos (-1 = null)
    (pid("UnitBuildingControlSelectCallPacket"), w.result())
}

/// CommandUnitsCallPacket: intIds, buildTarget, unitTarget, posTarget, queue, final
/// Targets: all null = move to pos; unitTarget set = attack/follow unit;
/// buildTarget set = attack/move to building.
pub fn build_command_units(
    unit_ids: &[i32],
    build_target: Option<i32>,
    unit_target: Option<i32>,
    pos_target: Option<(f32, f32)>,
    queue_command: bool,
    final_batch: bool,
) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    put_ints(&mut w, unit_ids);
    w.i(build_target.unwrap_or(-1));                    // writeBuilding: i pos
    match unit_target {
        Some(id) => { w.b(2); w.i(id); }                // writeUnit regular
        None => { w.b(0); w.i(0); }                     // writeUnit null
    }
    match pos_target {
        Some((x, y)) => { w.f(x); w.f(y); }
        None => { w.f(0.0); w.f(0.0); }
    }
    w.bool(queue_command);
    w.bool(final_batch);
    (pid("CommandUnitsCallPacket"), w.result())
}

/// SetUnitCommandCallPacket: intIds + command id byte
pub fn build_set_unit_command(unit_ids: &[i32], command_id: i8) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    put_ints(&mut w, unit_ids);
    w.b(command_id as u8);
    (pid("SetUnitCommandCallPacket"), w.result())
}

/// SetUnitStanceCallPacket: intIds + stance byte + enable bool
pub fn build_set_unit_stance(unit_ids: &[i32], stance_id: u8, enable: bool) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    put_ints(&mut w, unit_ids);
    w.b(stance_id);
    w.bool(enable);
    (pid("SetUnitStanceCallPacket"), w.result())
}

/// RequestItemCallPacket (take items from core into player unit):
/// building pos, item id, amount
pub fn build_request_item(build_pos: i32, item_id: i16, amount: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(build_pos);
    w.s(item_id);
    w.i(amount);
    (pid("RequestItemCallPacket"), w.result())
}

/// TakeItemsCallPacket (transfer between buildings/units):
/// from building pos, item id, amount, to unit
pub fn build_take_items(build_pos: i32, item_id: i16, amount: i32, to_unit: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(build_pos);
    w.s(item_id);
    w.i(amount);
    w.b(2); w.i(to_unit);       // writeUnit
    (pid("TakeItemsCallPacket"), w.result())
}

/// DropItemCallPacket: angle f
pub fn build_drop_item(angle: f32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.f(angle);
    (pid("DropItemCallPacket"), w.result())
}

/// RequestBuildPayloadCallPacket: pick up a building (payload units)
pub fn build_request_build_payload(build_pos: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(build_pos);
    (pid("RequestBuildPayloadCallPacket"), w.result())
}

/// RequestDropPayloadCallPacket: drop carried payload at x,y
pub fn build_request_drop_payload(x: f32, y: f32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.f(x); w.f(y);
    (pid("RequestDropPayloadCallPacket"), w.result())
}

/// RequestUnitPayloadCallPacket: pick up a unit into payload bay
pub fn build_request_unit_payload(unit_target: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(2); w.i(unit_target);   // writeUnit
    (pid("RequestUnitPayloadCallPacket"), w.result())
}

/// TileTapCallPacket: tap a tile (interact)
pub fn build_tile_tap(tile_pos: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(tile_pos);
    (pid("TileTapCallPacket"), w.result())
}

/// TileConfigCallPacket: configure a building with a typed object value
pub fn build_tile_config(build_pos: i32, value: &ConfigValue) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(build_pos);
    write_config_object(&mut w, value);
    (pid("TileConfigCallPacket"), w.result())
}

/// RemoveQueueBlockCallPacket: remove block from build queue
pub fn build_remove_queue_block(x: i32, y: i32, breaking: bool) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(x); w.i(y);
    w.bool(breaking);
    (pid("RemoveQueueBlockCallPacket"), w.result())
}

/// SetCameraPositionCallPacket: camera x,y (some servers require it for snapshots)
pub fn build_set_camera(x: f32, y: f32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.f(x); w.f(y);
    (pid("SetCameraPositionCallPacket"), w.result())
}

/// RequestBlockSnapshotCallPacket: i pos — asks server for full building state
pub fn build_request_block_snapshot(pos: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.i(pos);
    (pid("RequestBlockSnapshotCallPacket"), w.result())
}

/// TransferItemToUnitCallPacket: s item, f x, f y, i entityId
/// Places a carried item onto a unit/building at world position.
pub fn build_transfer_item_to_unit(item_id: i16, x: f32, y: f32, entity_id: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.s(item_id);
    w.f(x).f(y);
    w.i(entity_id);
    (pid("TransferItemToUnitCallPacket"), w.result())
}

/// PickedBuildPayloadCallPacket: writeUnit(unit), i buildPos, bool onGround
pub fn build_picked_build_payload(unit_id: i32, build_pos: i32, on_ground: bool) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(2); w.i(unit_id);
    w.i(build_pos);
    w.bool(on_ground);
    (pid("PickedBuildPayloadCallPacket"), w.result())
}

/// PickedUnitPayloadCallPacket: writeUnit(carrier), writeUnit(target)
pub fn build_picked_unit_payload(carrier_id: i32, target_id: i32) -> (u8, Vec<u8>) {
    let mut w = Writes::new();
    w.b(2); w.i(carrier_id);
    w.b(2); w.i(target_id);
    (pid("PickedUnitPayloadCallPacket"), w.result())
}

/// ConfigValue — subset of TypeIO.writeObject types for TileConfig.
#[derive(Debug, Clone)]
pub enum ConfigValue {
    Null,
    Int(i32),
    Long(i64),
    Float(f32),
    Str(String),
    Content(u8, i16),        // (ContentType ordinal, content id)
    Point2(i32, i32),        // packed x,y ints
    Point2List(Vec<(i32, i32)>),
    Bool(bool),
    Building(i32),           // building pos
    Unit(i32),               // unit id
    Vec2(f32, f32),
    Team(u8),
    IntList(Vec<i32>),
}

fn write_config_object(w: &mut Writes, v: &ConfigValue) {
    match v {
        ConfigValue::Null => { w.b(0); }
        ConfigValue::Int(i) => { w.b(1); w.i(*i); }
        ConfigValue::Long(l) => { w.b(2); w.l(*l); }
        ConfigValue::Float(f) => { w.b(3); w.f(*f); }
        ConfigValue::Str(s) => { w.b(4); w.type_string(Some(s)); }  // TypeIO.writeString = b(1)+utf
        ConfigValue::Content(t, id) => { w.b(5); w.b(*t); w.s(*id); }
        ConfigValue::Point2(x, y) => { w.b(7); w.i(*x); w.i(*y); }  // two i32, NOT packed
        ConfigValue::Point2List(pts) => {
            w.b(8);
            w.b(pts.len().min(255) as u8);                          // byte count
            for (x, y) in pts.iter().take(255) { w.i(pack_point(*x, *y)); }
        }
        ConfigValue::Bool(b) => { w.b(10); w.bool(*b); }
        ConfigValue::Building(pos) => { w.b(12); w.i(*pos); }
        ConfigValue::Unit(id) => { w.b(17); w.i(*id); }
        ConfigValue::Vec2(x, y) => { w.b(19); w.f(*x); w.f(*y); }
        ConfigValue::Team(t) => { w.b(20); w.b(*t); }
        ConfigValue::IntList(items) => {
            w.b(6);
            w.s(items.len().min(1000) as i16);
            for it in items.iter().take(1000) { w.i(*it); }
        }
    }
}

pub fn pack_point(x: i32, y: i32) -> i32 { (y << 16) | (x & 0xFFFF) }
