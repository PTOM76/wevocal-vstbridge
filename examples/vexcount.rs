//! DLL の実行できるセクションを逆アセンブルし、VEX（AVX）の命令の種類と回数、ymm を使う数を出す（AVX への対応の見積もり）。
//! cargo run --release --example vexcount -- <dll>
use iced_x86::{Decoder, DecoderOptions, EncodingKind, Formatter, IntelFormatter, Register};
use object::{Object, ObjectSection, SectionKind};
use std::collections::HashMap;

fn main() {
    let path = std::env::args().nth(1).expect("dll");
    let data = std::fs::read(path).expect("read");
    let file = object::File::parse(&*data).expect("parse");
    let mut kinds: HashMap<String, (u64, bool)> = HashMap::new();
    let (mut total, mut vex, mut ymm) = (0u64, 0u64, 0u64);
    for s in file.sections().filter(|s| s.kind() == SectionKind::Text) {
        let bytes = s.data().unwrap_or(&[]);
        let mut d = Decoder::with_ip(64, bytes, s.address(), DecoderOptions::NONE);
        for ins in &mut d {
            total += 1;
            if !matches!(ins.encoding(), EncodingKind::VEX | EncodingKind::EVEX) {
                continue;
            }
            vex += 1;
            let wide = (0..ins.op_count()).any(|k| ins.op_register(k).is_ymm()) || ins.memory_size().size() == 32;
            if wide {
                ymm += 1;
            }
            let e = kinds.entry(format!("{:?}", ins.mnemonic())).or_default();
            e.0 += 1;
            e.1 |= wide;
        }
    }
    let _ = (IntelFormatter::new().options(), Register::None);
    println!("命令 {total}、VEX {vex}、ymm を使う {ymm}、種類 {}", kinds.len());
    let mut v: Vec<_> = kinds.into_iter().collect();
    v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    for (k, (n, w)) in v {
        println!("{n:8} {k}{}", if w { " (ymm)" } else { "" });
    }
}
