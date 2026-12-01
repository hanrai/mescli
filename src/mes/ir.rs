/// 半开区间 `[start, end)`，文件内偏移（阶段一不换算运行时地址）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InsnKind {
    Return,
    NewLine,
    /// 骨架：1 字节前进；后续切片再拆真实语义。
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insn {
    pub span: Span,
    pub opcode: u8,
    pub kind: InsnKind,
    /// 仅与旧 MesDecoder 文本兼容；分析禁止反向解析。
    pub explorer_text: String,
}

/// 阶段一可先只包 `Vec<Insn>`；诊断字段后续再加。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecodedMes {
    pub instructions: Vec<Insn>,
}
