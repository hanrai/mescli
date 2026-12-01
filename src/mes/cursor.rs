use anyhow::{bail, Result};

/// 字节游标；位置以文件内偏移计。
#[derive(Debug)]
pub struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self> {
        if bytes.len() > u32::MAX as usize {
            bail!("MES larger than u32::MAX ({} bytes)", bytes.len());
        }
        Ok(Self { bytes, pos: 0 })
    }

    pub fn pos(&self) -> u32 {
        self.pos as u32
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    /// 读 1 字节并前进；EOF 失败（禁止零进度）。
    pub fn read_u8(&mut self) -> Result<u8> {
        if self.pos >= self.bytes.len() {
            bail!("unexpected EOF at offset {}", self.pos);
        }
        let b = self.bytes[self.pos];
        self.pos += 1;
        Ok(b)
    }
}
