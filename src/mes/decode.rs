use anyhow::Result;

use super::cursor::Cursor;
use super::ir::{DecodedMes, Insn, InsnKind, Span};

/// 译码状态（≠ 游戏运行时）。骨架阶段尚无 Calculate / 子命令，先空壳。
#[derive(Debug, Default, Clone)]
pub struct DecodeState;

pub fn decode_insns(bytes: &[u8]) -> Result<DecodedMes> {
    let mut cursor = Cursor::new(bytes)?;
    let mut state = DecodeState;
    let mut instructions = Vec::new();
    while !cursor.at_end() {
        instructions.push(decode_one(&mut cursor, &mut state)?);
    }
    Ok(DecodedMes { instructions })
}

/// 成功必须推进游标；未知 opcode 按 1 字节前进，避免死循环。
pub fn decode_one(cursor: &mut Cursor<'_>, _state: &mut DecodeState) -> Result<Insn> {
    let start = cursor.pos();
    let opcode = cursor.read_u8()?;
    let (kind, explorer_text) = match opcode {
        0x00 => (InsnKind::Return, "return;\n".to_string()),
        0x11 => (InsnKind::NewLine, "NewLine();\n".to_string()),
        // GetNumber = 十进制；旧工具无分号。
        other => (
            InsnKind::Unknown,
            format!("UnknownCommand_{other}\n"),
        ),
    };
    Ok(Insn {
        span: Span {
            start,
            end: cursor.pos(),
        },
        opcode,
        kind,
        explorer_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_bytes() {
        let mes = decode_insns(&[]).unwrap();
        assert!(mes.instructions.is_empty());
    }

    #[test]
    fn opcode_return() {
        let mes = decode_insns(&[0x00]).unwrap();
        assert_eq!(mes.instructions.len(), 1);
        let insn = &mes.instructions[0];
        assert_eq!(insn.opcode, 0x00);
        assert_eq!(insn.kind, InsnKind::Return);
        assert_eq!(insn.span, Span { start: 0, end: 1 });
        assert_eq!(insn.explorer_text, "return;\n");
    }

    #[test]
    fn opcode_newline() {
        let mes = decode_insns(&[0x11]).unwrap();
        let insn = &mes.instructions[0];
        assert_eq!(insn.kind, InsnKind::NewLine);
        assert_eq!(insn.explorer_text, "NewLine();\n");
    }

    #[test]
    fn unknown_advances_one_byte_decimal() {
        let mes = decode_insns(&[0x03, 0xFF]).unwrap();
        assert_eq!(mes.instructions.len(), 2);
        assert_eq!(mes.instructions[0].kind, InsnKind::Unknown);
        assert_eq!(mes.instructions[0].explorer_text, "UnknownCommand_3\n");
        assert_eq!(mes.instructions[0].span, Span { start: 0, end: 1 });
        assert_eq!(mes.instructions[1].explorer_text, "UnknownCommand_255\n");
        assert_eq!(mes.instructions[1].span, Span { start: 1, end: 2 });
    }

    #[test]
    fn spans_monotonic_abutting() {
        let mes = decode_insns(&[0x00, 0x11, 0x2A]).unwrap();
        let spans: Vec<_> = mes.instructions.iter().map(|i| i.span).collect();
        assert_eq!(
            spans,
            vec![
                Span { start: 0, end: 1 },
                Span { start: 1, end: 2 },
                Span { start: 2, end: 3 },
            ]
        );
        for w in spans.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
    }
}
