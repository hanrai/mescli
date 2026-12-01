use super::ir::DecodedMes;

/// 对齐 `MesDecoder::Decode` 外壳：`{\n` + `pos:\t` + body + `}\n`。
pub fn print_explorer(mes: &DecodedMes) -> String {
    let mut out = String::from("{\n");
    for insn in &mes.instructions {
        out.push_str(&format!("{}:\t{}", insn.span.start, insn.explorer_text));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mes::decode::decode_insns;

    #[test]
    fn empty_shell() {
        assert_eq!(print_explorer(&decode_insns(&[]).unwrap()), "{\n}\n");
    }

    #[test]
    fn mixed_opcodes() {
        let text = print_explorer(&decode_insns(&[0x00, 0x11, 0x03]).unwrap());
        assert_eq!(
            text,
            "{\n0:\treturn;\n1:\tNewLine();\n2:\tUnknownCommand_3\n}\n"
        );
    }
}
