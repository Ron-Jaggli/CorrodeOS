//! Venus command-stream (`vn_cs`) wire encoder and bounds-checked decoder.
//!
//! Wire primitive layout matches Mesa / virglrenderer `VK_MESA_venus_protocol`:
//! - All integers are little-endian.
//! - `u8` / `u16` scalars occupy 4 bytes.
//! - `u64` / `i64` / `size_t` / handles / array counts / simple pointers occupy
//!   8 bytes with 4-byte stream alignment.
//! - Variable byte/char arrays are padded with zeros to a 4-byte boundary.

use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    UnexpectedCommand { expected: i32, actual: i32 },
    NullPointer,
    ArrayCountMismatch { expected: u64, actual: u64 },
    VulkanError(i32),
    InvalidData,
}

#[derive(Clone, Debug, Default)]
pub struct CsEncoder {
    buf: Vec<u8>,
}

impl CsEncoder {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.buf
    }

    pub fn begin_cmd(&mut self, cmd_type: i32, flags: u32) {
        self.write_i32(cmd_type);
        self.write_u32(flags);
    }

    pub fn write_u8(&mut self, val: u8) {
        self.buf.extend_from_slice(&[val, 0, 0, 0]);
    }

    pub fn write_u16(&mut self, val: u16) {
        let b = val.to_le_bytes();
        self.buf.extend_from_slice(&[b[0], b[1], 0, 0]);
    }

    pub fn write_u32(&mut self, val: u32) {
        self.buf.extend_from_slice(&val.to_le_bytes());
    }

    pub fn write_i32(&mut self, val: i32) {
        self.buf.extend_from_slice(&val.to_le_bytes());
    }

    pub fn write_f32(&mut self, val: f32) {
        self.write_u32(val.to_bits());
    }

    pub fn write_bool32(&mut self, val: bool) {
        self.write_u32(if val { 1 } else { 0 });
    }

    pub fn write_u64(&mut self, val: u64) {
        self.buf.extend_from_slice(&val.to_le_bytes());
    }

    pub fn write_i64(&mut self, val: i64) {
        self.buf.extend_from_slice(&val.to_le_bytes());
    }

    pub fn write_size(&mut self, val: usize) {
        self.write_u64(val as u64);
    }

    pub fn write_handle(&mut self, val: u64) {
        self.write_u64(val);
    }

    pub fn write_simple_pointer(&mut self, non_null: bool) {
        self.write_u64(if non_null { 1 } else { 0 });
    }

    pub fn write_array_size(&mut self, count: usize) {
        self.write_u64(count as u64);
    }

    pub fn write_u32_array(&mut self, vals: &[u32]) {
        for &v in vals {
            self.write_u32(v);
        }
    }

    pub fn write_i32_array(&mut self, vals: &[i32]) {
        for &v in vals {
            self.write_i32(v);
        }
    }

    pub fn write_f32_array(&mut self, vals: &[f32]) {
        for &v in vals {
            self.write_f32(v);
        }
    }

    pub fn write_u64_array(&mut self, vals: &[u64]) {
        for &v in vals {
            self.write_u64(v);
        }
    }

    pub fn write_blob_array(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        let rem = bytes.len() & 3;
        if rem != 0 {
            let pad = 4 - rem;
            self.buf.resize(self.buf.len() + pad, 0);
        }
    }

    /// Encode a nullable C-string pointer as `array_size` + NUL-terminated bytes (4B-padded).
    pub fn write_cstr_opt(&mut self, s: Option<&str>) {
        match s {
            Some(s) => {
                self.write_array_size(s.len() + 1);
                self.buf.extend_from_slice(s.as_bytes());
                self.buf.push(0);
                let rem = (s.len() + 1) & 3;
                if rem != 0 {
                    self.buf.resize(self.buf.len() + (4 - rem), 0);
                }
            }
            None => self.write_array_size(0),
        }
    }
}

pub struct CsDecoder<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> CsDecoder<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(len).ok_or(DecodeError::Truncated)?;
        if end > self.buf.len() {
            return Err(DecodeError::Truncated);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn expect_reply_cmd(&mut self, expected: i32) -> Result<(), DecodeError> {
        let actual = self.read_i32()?;
        if actual != expected {
            return Err(DecodeError::UnexpectedCommand { expected, actual });
        }
        Ok(())
    }

    pub fn read_vk_result(&mut self) -> Result<i32, DecodeError> {
        let r = self.read_i32()?;
        if r < 0 {
            return Err(DecodeError::VulkanError(r));
        }
        Ok(r)
    }

    pub fn read_u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32(&mut self) -> Result<i32, DecodeError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_bits(self.read_u32()?))
    }

    pub fn read_bool32(&mut self) -> Result<bool, DecodeError> {
        Ok(self.read_u32()? != 0)
    }

    pub fn read_u64(&mut self) -> Result<u64, DecodeError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_handle(&mut self) -> Result<u64, DecodeError> {
        self.read_u64()
    }

    pub fn read_simple_pointer(&mut self) -> Result<bool, DecodeError> {
        Ok(self.read_u64()? != 0)
    }

    pub fn expect_non_null_pointer(&mut self) -> Result<(), DecodeError> {
        if !self.read_simple_pointer()? {
            return Err(DecodeError::NullPointer);
        }
        Ok(())
    }

    pub fn read_array_size(&mut self) -> Result<u64, DecodeError> {
        self.read_u64()
    }

    pub fn expect_array_size(&mut self, expected: u64) -> Result<u64, DecodeError> {
        let actual = self.read_u64()?;
        if actual != expected {
            return Err(DecodeError::ArrayCountMismatch { expected, actual });
        }
        Ok(actual)
    }

    pub fn read_blob(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let padded = (len + 3) & !3;
        let slice = self.take(padded)?;
        Ok(&slice[..len])
    }

    pub fn skip(&mut self, bytes: usize) -> Result<(), DecodeError> {
        let _ = self.take(bytes)?;
        Ok(())
    }
}
