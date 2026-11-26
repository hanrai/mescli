//! Nanpa2 ARC LZSS：对齐 elfExplorer / 原版 `DecodeArcMes`。
//!
//! 1MiB（`OLD_ENGINE_MAX_DECODED`）仅供旧引擎兼容检查，**不是**解码上限。

/// 旧版 explorer / 引擎固定解压缓冲大小；超出可能在旧运行时故障。
pub const OLD_ENGINE_MAX_DECODED: usize = 1 << 20;

pub fn exceeds_old_engine_limit(decoded_len: usize) -> bool {
    decoded_len > OLD_ENGINE_MAX_DECODED
}

/// 对齐 `DecodeArcMes`；输出可超过 1MiB。
pub fn decode(src: &[u8]) -> Vec<u8> {
    let mut dict = [0u8; 4096];
    let mut dict_pos = 4078usize;
    let mut out = Vec::with_capacity(OLD_ENGINE_MAX_DECODED);
    let mut i = 0usize;
    let mut flags = 0u16;

    loop {
        flags >>= 1;
        if flags & 0b1_0000_0000 == 0 {
            if i >= src.len() {
                break;
            }
            flags = u16::from(src[i]) | 0b1111_1111_0000_0000;
            i += 1;
        }
        if i >= src.len() {
            break;
        }

        if flags & 0b1 != 0 {
            let b = src[i];
            i += 1;
            out.push(b);
            dict[dict_pos] = b;
            dict_pos = (dict_pos + 1) & 0b1111_1111_1111;
        } else {
            if i + 1 >= src.len() {
                break;
            }
            let offset = src[i] as usize;
            let b = src[i + 1] as usize;
            i += 2;
            let pos = ((b & 0b1111_0000) << 4) | offset;
            let n = (b & 0b1111) + 3;
            for k in 0..n {
                let byte = dict[(pos + k) & 0b1111_1111_1111];
                out.push(byte);
                dict[dict_pos] = byte;
                dict_pos = (dict_pos + 1) & 0b1111_1111_1111;
            }
        }
    }
    out
}

/// 贪心编码；只保证 `decode(encode(x)) == x`，不追求与原版 ARC 字节一致。
pub fn encode(plain: &[u8]) -> Vec<u8> {
    let mut dict = [0u8; 4096];
    let mut dict_pos = 4078usize;
    let mut out = Vec::with_capacity(OLD_ENGINE_MAX_DECODED);
    let mut i = 0usize;
    let mut flag = 0u8;
    let mut flag_bits = 0u8;
    let mut flag_at = 0usize;

    while i < plain.len() {
        if flag_bits == 0 {
            flag_at = out.len();
            out.push(0);
            flag = 0;
        }

        let (mpos, mlen) = find_longest_match(&dict, dict_pos, plain, i);
        if mlen >= 3 {
            out.push((mpos & 0b1111_1111) as u8);
            out.push((((mpos >> 4) & 0b1111_0000) | (mlen - 3)) as u8);
            for k in 0..mlen {
                let byte = plain[i + k];
                dict[dict_pos] = byte;
                dict_pos = (dict_pos + 1) & 0b1111_1111_1111;
            }
            i += mlen;
        } else {
            flag |= 1 << flag_bits;
            let byte = plain[i];
            out.push(byte);
            dict[dict_pos] = byte;
            dict_pos = (dict_pos + 1) & 0b1111_1111_1111;
            i += 1;
        }

        flag_bits += 1;
        if flag_bits == 8 {
            out[flag_at] = flag;
            flag_bits = 0;
        }
    }
    if flag_bits > 0 {
        out[flag_at] = flag;
    }
    out
}

fn find_longest_match(
    dict: &[u8; 4096],
    dict_pos: usize,
    plain: &[u8],
    i: usize,
) -> (usize, usize) {
    let max_len = (plain.len() - i).min(18);
    if max_len < 3 {
        return (0, 0);
    }

    let mut best_pos = 0usize;
    let mut best_len = 0usize;

    for start in 0..4096 {
        let mut tmp = *dict;
        let mut dp = dict_pos;
        let mut len = 0usize;
        while len < max_len {
            let b = tmp[(start + len) & 0b1111_1111_1111];
            if b != plain[i + len] {
                break;
            }
            tmp[dp] = b;
            dp = (dp + 1) & 0b1111_1111_1111;
            len += 1;
        }
        if len > best_len {
            best_len = len;
            best_pos = start;
            if best_len == max_len {
                break;
            }
        }
    }

    if best_len < 3 {
        (0, 0)
    } else {
        (best_pos, best_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compat_limit() {
        assert!(!exceeds_old_engine_limit(OLD_ENGINE_MAX_DECODED));
        assert!(exceeds_old_engine_limit(OLD_ENGINE_MAX_DECODED + 1));
    }

    #[test]
    fn decode_literals() {
        // flag=0b1111_1111 → 8 literals: ABCDEFGH
        let src = [0b1111_1111, b'A', b'B', b'C', b'D', b'E', b'F', b'G', b'H'];
        assert_eq!(decode(&src), b"ABCDEFGH");
    }

    #[test]
    fn decode_match_from_zeros() {
        // 3 zero bytes via match at pos 0, len 3: flag bit0=0, offset=0, b=0
        let src = [0x00, 0x00, 0x00];
        assert_eq!(decode(&src), [0, 0, 0]);
    }

    #[test]
    fn round_trip_samples() {
        for sample in [
            &b""[..],
            b"a",
            b"abc",
            b"aaaaaaaaaaaaaaaaaaaa",
            b"Hello, Nanpa2 LZSS!",
            &[0u8; 100][..],
        ] {
            assert_eq!(decode(&encode(sample)), sample);
        }
        let long_rep = vec![b'Z'; 5000];
        assert_eq!(decode(&encode(&long_rep)), long_rep);
    }
}
