//! C のランタイム（MSVCR120、MSVCP120 など。DLL に付いてこないもの）の主な関数をホストで用意する。
//! メモリ（malloc、new）、文字列、文字の種類、書式（sprintf 系）、初期化（_initterm）。ファイルは開けないことにし、C++ の例外は止める
use crate::emu::{Emu, HostFn};
use crate::host_stubs::{arg, read_wstr};
use crate::mem::{Fault, R};

/// C のランタイムの DLL か（名前は大文字）
pub fn is_crt(dll: &str) -> bool {
    dll.starts_with("MSVCR") || dll.starts_with("MSVCP") || dll.starts_with("UCRTBASE") || dll.starts_with("API-MS-WIN-CRT-") || dll.starts_with("VCRUNTIME")
}

fn f(g: impl Fn(&mut Emu) -> R<u64> + 'static) -> Option<HostFn> {
    Some(Box::new(g))
}

/// 止める（C++ の例外、純粋仮想関数の呼び出しなど、続けられないもの）
fn stop(what: &'static str) -> Option<HostFn> {
    f(move |_| Err(Fault(format!("C のランタイム: {what}"))))
}

fn ptr_size(e: &Emu) -> u64 {
    if e.bits == 64 { 8 } else { 4 }
}

fn read_bytes(e: &Emu, at: u64, n: usize) -> R<Vec<u8>> {
    let mut v = vec![0u8; n];
    e.mem.read(at, &mut v)?;
    Ok(v)
}

fn cstr_len(e: &Emu, at: u64) -> R<u64> {
    let mut n = 0;
    while e.mem.read_n(at + n, 1)? != 0 {
        n += 1;
    }
    Ok(n)
}

fn wstr_len(e: &Emu, at: u64) -> R<u64> {
    let mut n = 0;
    while e.mem.read_n(at + n * 2, 2)? != 0 {
        n += 1;
    }
    Ok(n)
}

fn write_cstr(e: &mut Emu, at: u64, s: &[u8]) -> R<()> {
    e.mem.write(at, s)?;
    e.mem.write_n(at + s.len() as u64, 1, 0)
}

fn write_wide(e: &mut Emu, at: u64, s: &[u16]) -> R<()> {
    for (i, u) in s.iter().enumerate() {
        e.mem.write_n(at + i as u64 * 2, 2, *u as u64)?;
    }
    e.mem.write_n(at + s.len() as u64 * 2, 2, 0)
}

/// 確保（heap_alloc）と、大きさを変える（中身を写す）
fn realloc(e: &mut Emu, p: u64, size: u64) -> R<u64> {
    let q = e.heap_alloc(size as usize, false)?;
    if p != 0 {
        let old = e.heap_sizes.get(&p).copied().unwrap_or(0).min(size as usize);
        let data = read_bytes(e, p, old)?;
        e.mem.write(q, &data)?;
        e.heap_free(p);
    }
    Ok(q)
}

/// 大文字小文字を区別しない比較（n 文字まで。wide は 2 バイトずつ）
fn icmp(e: &Emu, a: u64, b: u64, n: u64, wide: bool) -> R<u64> {
    let w = if wide { 2 } else { 1 };
    for i in 0..n {
        let x = e.mem.read_n(a + i * w, w as usize)? as u32;
        let y = e.mem.read_n(b + i * w, w as usize)? as u32;
        let lx = char::from_u32(x).map_or(x, |c| c.to_lowercase().next().unwrap_or(c) as u32);
        let ly = char::from_u32(y).map_or(y, |c| c.to_lowercase().next().unwrap_or(c) as u32);
        if lx != ly {
            return Ok(if lx < ly { -1i64 as u64 } else { 1 });
        }
        if x == 0 {
            return Ok(0);
        }
    }
    Ok(0)
}

/// 書式の引数の読み方（sprintf は呼び出しの引数、v 系は va_list の番地から順に）
enum Args {
    Call(u64),
    List(u64),
}

impl Args {
    fn next(&mut self, e: &Emu) -> R<u64> {
        match self {
            Args::Call(n) => {
                *n += 1;
                arg(e, *n - 1)
            }
            Args::List(p) => {
                let s = ptr_size(e);
                // 32 ビットの double は 8 バイト（呼ぶ側で next64 を使う）
                let v = e.mem.read_n(*p, s as usize)?;
                *p += s;
                Ok(v)
            }
        }
    }
    /// 64 ビットの値（32 ビットの double と __int64 は 2 つ分）
    fn next64(&mut self, e: &Emu) -> R<u64> {
        if e.bits == 64 {
            return self.next(e);
        }
        let lo = self.next(e)?;
        let hi = self.next(e)?;
        Ok(lo | hi << 32)
    }
}

/// printf の書式で文字列を作る（%d %i %u %x %X %o %c %s %S %f %e %g %p %%、幅、精度、- 0 +、l ll I64 h）
fn format(e: &Emu, fmt: &[u16], wide: bool, mut args: Args) -> R<Vec<u16>> {
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    let put = |out: &mut Vec<u16>, s: &str| out.extend(s.encode_utf16());
    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != '%' as u16 {
            out.push(c);
            continue;
        }
        let (mut left, mut zero, mut plus) = (false, false, false);
        while i < fmt.len() {
            match fmt[i] as u8 {
                b'-' => left = true,
                b'0' => zero = true,
                b'+' => plus = true,
                b' ' | b'#' => {}
                _ => break,
            }
            i += 1;
        }
        let num = |i: &mut usize, args: &mut Args| -> R<Option<usize>> {
            if *i < fmt.len() && fmt[*i] == '*' as u16 {
                *i += 1;
                return Ok(Some(args.next(e)? as i32 as usize));
            }
            let mut v = None;
            while *i < fmt.len() && (fmt[*i] as u8).is_ascii_digit() && fmt[*i] < 128 {
                v = Some(v.unwrap_or(0) * 10 + (fmt[*i] as u8 - b'0') as usize);
                *i += 1;
            }
            Ok(v)
        };
        let width = num(&mut i, &mut args)?.unwrap_or(0);
        let prec = if i < fmt.len() && fmt[i] == '.' as u16 {
            i += 1;
            Some(num(&mut i, &mut args)?.unwrap_or(0))
        } else {
            None
        };
        // 長さの指定
        let mut long = false;
        let mut short_str = false;
        let mut long_str = false;
        loop {
            if i >= fmt.len() {
                break;
            }
            match fmt[i] as u8 {
                b'l' => {
                    if i + 1 < fmt.len() && fmt[i + 1] == 'l' as u16 {
                        i += 1;
                        long = true;
                    }
                    long_str = true;
                }
                b'h' => short_str = true,
                b'I' => {
                    if fmt.get(i + 1..i + 3).is_some_and(|s| s == ['6' as u16, '4' as u16]) {
                        i += 2;
                        long = true;
                    } else if fmt.get(i + 1..i + 3).is_some_and(|s| s == ['3' as u16, '2' as u16]) {
                        i += 2;
                    } else {
                        long = e.bits == 64;
                    }
                }
                b'z' | b'j' | b't' => long = e.bits == 64,
                b'L' | b'w' => long_str = true,
                _ => break,
            }
            i += 1;
        }
        if i >= fmt.len() {
            break;
        }
        let conv = fmt[i] as u8;
        i += 1;
        let int = |args: &mut Args| -> R<u64> { if long { args.next64(e) } else { args.next(e).map(|v| v & 0xffff_ffff) } };
        let body: String = match conv {
            b'%' => "%".into(),
            b'd' | b'i' => {
                let v = int(&mut args)?;
                let v = if long { v as i64 } else { v as u32 as i32 as i64 };
                let s = v.unsigned_abs().to_string();
                let s = match prec {
                    Some(p) if s.len() < p => format!("{}{s}", "0".repeat(p - s.len())),
                    _ => s,
                };
                if v < 0 { format!("-{s}") } else if plus { format!("+{s}") } else { s }
            }
            b'u' => int(&mut args)?.to_string(),
            b'x' => format!("{:x}", int(&mut args)?),
            b'X' => format!("{:X}", int(&mut args)?),
            b'o' => format!("{:o}", int(&mut args)?),
            b'p' => format!("{:0w$X}", args.next(e)?, w = (ptr_size(e) * 2) as usize),
            b'c' | b'C' => char::from_u32(args.next(e)? as u32 & 0xffff).map(String::from).unwrap_or_default(),
            b's' | b'S' => {
                let p = args.next(e)?;
                // 文字列が wide か: %s は関数に合わせ、%S は逆、%ls は wide、%hs は narrow
                let w = if long_str { true } else if short_str { false } else { (conv == b's') == wide };
                let s = if p == 0 {
                    "(null)".to_string()
                } else if w {
                    read_wstr(e, p)?
                } else {
                    let n = cstr_len(e, p)? as usize;
                    String::from_utf8_lossy(&read_bytes(e, p, n)?).into_owned()
                };
                match prec {
                    Some(n) => s.chars().take(n).collect(),
                    None => s,
                }
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' => {
                let v = f64::from_bits(args.next64(e)?);
                let p = prec.unwrap_or(6);
                let s = match conv {
                    b'f' | b'F' => format!("{v:.p$}"),
                    b'e' | b'E' => c_exp(v, p, conv == b'E'),
                    _ => c_general(v, p),
                };
                if plus && v >= 0.0 { format!("+{s}") } else { s }
            }
            _ => String::new(),
        };
        let pad = width.saturating_sub(body.chars().count());
        let numeric = matches!(conv, b'd' | b'i' | b'u' | b'x' | b'X' | b'o' | b'f' | b'F' | b'e' | b'E' | b'g' | b'G');
        if left {
            put(&mut out, &body);
            put(&mut out, &" ".repeat(pad));
        } else if zero && numeric {
            let (sign, rest) = if body.starts_with(['-', '+']) { body.split_at(1) } else { ("", body.as_str()) };
            put(&mut out, sign);
            put(&mut out, &"0".repeat(pad));
            put(&mut out, rest);
        } else {
            put(&mut out, &" ".repeat(pad));
            put(&mut out, &body);
        }
    }
    Ok(out)
}

/// %e の形（指数は 2 桁以上。C と同じ）
fn c_exp(v: f64, p: usize, upper: bool) -> String {
    let s = format!("{v:.p$e}");
    let (m, x) = s.split_once('e').unwrap_or((&s, "0"));
    let n: i32 = x.parse().unwrap_or(0);
    let r = format!("{m}e{}{:02}", if n < 0 { '-' } else { '+' }, n.abs());
    if upper { r.to_uppercase() } else { r }
}

/// %g の形（有効桁 p。指数が小さければ %f、大きければ %e。末尾の 0 は消す）
fn c_general(v: f64, p: usize) -> String {
    let p = p.max(1);
    if v == 0.0 {
        return "0".into();
    }
    let x = v.abs().log10().floor() as i32;
    let trim = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if x < -4 || x >= p as i32 {
        let s = c_exp(v, p - 1, false);
        let (m, ex) = s.split_once('e').unwrap();
        format!("{}e{ex}", trim(m.to_string()))
    } else {
        trim(format!("{v:.prec$}", prec = (p as i32 - 1 - x).max(0) as usize))
    }
}

/// 書式の文字列を読む（wide なら 2 バイトずつ）
fn read_fmt(e: &Emu, p: u64, wide: bool) -> R<Vec<u16>> {
    if wide {
        let n = wstr_len(e, p)? as usize;
        return (0..n).map(|i| Ok(e.mem.read_n(p + i as u64 * 2, 2)? as u16)).collect();
    }
    let n = cstr_len(e, p)? as usize;
    Ok(read_bytes(e, p, n)?.into_iter().map(|b| b as u16).collect())
}

/// 作った文字列を buf に書く。count（文字数。None は制限なし）に収まらなければ count 文字まで書いて -1（MS の _vsnprintf と同じ）
fn put_out(e: &mut Emu, buf: u64, s: &[u16], count: Option<u64>, wide: bool) -> R<u64> {
    let fits = count.map_or(true, |c| (s.len() as u64) < c);
    let n = if fits { s.len() } else { count.unwrap() as usize };
    if wide {
        for (i, u) in s[..n].iter().enumerate() {
            e.mem.write_n(buf + i as u64 * 2, 2, *u as u64)?;
        }
        if fits {
            e.mem.write_n(buf + n as u64 * 2, 2, 0)?;
        }
    } else {
        let bytes: Vec<u8> = s[..n].iter().map(|&u| if u < 256 { u as u8 } else { b'?' }).collect();
        e.mem.write(buf, &bytes)?;
        if fits {
            e.mem.write_n(buf + n as u64, 1, 0)?;
        }
    }
    Ok(if fits { s.len() as u64 } else { -1i64 as u64 })
}

/// sscanf（%d %i %u %x %f %lf %s %c と、空白、そのままの文字）。読めた数を返す
fn scan(e: &mut Emu, input: &[u8], fmt: &[u8], mut next: impl FnMut(&Emu) -> R<u64>) -> R<u64> {
    let (mut i, mut k, mut count) = (0usize, 0usize, 0u64);
    let skip_ws = |i: &mut usize| {
        while *i < input.len() && input[*i].is_ascii_whitespace() {
            *i += 1;
        }
    };
    while k < fmt.len() {
        let c = fmt[k];
        k += 1;
        if c.is_ascii_whitespace() {
            skip_ws(&mut i);
            continue;
        }
        if c != b'%' {
            if input.get(i) != Some(&c) {
                break;
            }
            i += 1;
            continue;
        }
        let mut long = false;
        while k < fmt.len() && matches!(fmt[k], b'l' | b'h' | b'L') {
            long |= fmt[k] == b'l';
            k += 1;
        }
        let Some(&conv) = fmt.get(k) else { break };
        k += 1;
        if conv != b'c' {
            skip_ws(&mut i);
        }
        let start = i;
        let take = |i: &mut usize, ok: &dyn Fn(u8) -> bool| {
            if *i < input.len() && matches!(input[*i], b'+' | b'-') {
                *i += 1;
            }
            while *i < input.len() && ok(input[*i]) {
                *i += 1;
            }
        };
        let text = |a: usize, b: usize| std::str::from_utf8(&input[a..b]).unwrap_or("").to_string();
        match conv {
            b'd' | b'i' | b'u' => {
                take(&mut i, &|b| b.is_ascii_digit());
                let Ok(v) = text(start, i).parse::<i64>() else { break };
                let p = next(e)?;
                e.mem.write_n(p, 4, v as u64 & 0xffff_ffff)?;
            }
            b'x' | b'X' => {
                take(&mut i, &|b| b.is_ascii_hexdigit());
                let Ok(v) = u64::from_str_radix(&text(start, i), 16) else { break };
                let p = next(e)?;
                e.mem.write_n(p, 4, v & 0xffff_ffff)?;
            }
            b'f' | b'e' | b'g' => {
                take(&mut i, &|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'-' | b'+'));
                let Ok(v) = text(start, i).parse::<f64>() else { break };
                let p = next(e)?;
                if long { e.mem.write_n(p, 8, v.to_bits())? } else { e.mem.write_n(p, 4, (v as f32).to_bits() as u64)? }
            }
            b's' => {
                while i < input.len() && !input[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i == start {
                    break;
                }
                let p = next(e)?;
                write_cstr(e, p, &input[start..i])?;
            }
            b'c' => {
                let Some(&b) = input.get(i) else { break };
                i += 1;
                let p = next(e)?;
                e.mem.write_n(p, 1, b as u64)?;
            }
            _ => break,
        }
        count += 1;
    }
    Ok(count)
}

/// _initterm の表（begin から end までの関数の番地）を順に呼ぶ。e_ なら 0 以外を返した所で止めて、その値を返す
fn initterm(e: &mut Emu, e_: bool) -> R<u64> {
    let (mut p, end) = (arg(e, 1)?, arg(e, 2)?);
    let s = ptr_size(e);
    while p < end {
        let func = e.mem.read_n(p, s as usize)?;
        p += s;
        if func == 0 {
            continue;
        }
        let r = e.call(func, &[])? & 0xffff_ffff;
        if e_ && r != 0 {
            return Ok(r);
        }
    }
    Ok(0)
}

/// 文字の種類（is 系）。c の値で調べる
fn ctype(name: &str, c: u32) -> bool {
    let Some(ch) = char::from_u32(c) else { return false };
    match name.trim_start_matches('_').trim_start_matches("isw").trim_start_matches("is") {
        "alnum" => ch.is_alphanumeric(),
        "alpha" => ch.is_alphabetic(),
        "digit" => ch.is_ascii_digit(),
        "space" => ch.is_whitespace(),
        "upper" => ch.is_uppercase(),
        "lower" => ch.is_lowercase(),
        "xdigit" => ch.is_ascii_hexdigit(),
        "punct" => ch.is_ascii_punctuation(),
        "print" => !ch.is_control(),
        "cntrl" => ch.is_control(),
        _ => false,
    }
}

/// C のランタイムの関数。知らないものは None（呼んだ側が 0 を返す仮のものにする）
pub fn resolve(name: &str) -> Option<HostFn> {
    match name {
        // ---- メモリ ----
        "malloc" | "_malloc_crt" | "??2@YAPEAX_K@Z" | "??_U@YAPEAX_K@Z" | "??2@YAPAXI@Z" | "??_U@YAPAXI@Z" => f(|e| {
            let n = arg(e, 1)?;
            e.heap_alloc(n as usize, false)
        }),
        "calloc" | "_calloc_crt" => f(|e| {
            let n = arg(e, 1)? * arg(e, 2)?;
            e.heap_alloc(n as usize, true)
        }),
        "realloc" | "_realloc_crt" => f(|e| {
            let (p, n) = (arg(e, 1)?, arg(e, 2)?);
            realloc(e, p, n)
        }),
        "free" | "??3@YAXPEAX@Z" | "??_V@YAXPEAX@Z" | "??3@YAXPAX@Z" | "??_V@YAXPAX@Z" | "_free_crt" => f(|e| {
            let p = arg(e, 1)?;
            e.heap_free(p);
            Ok(0)
        }),
        "memset" => f(|e| {
            let (p, v, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?);
            e.mem.write(p, &vec![v as u8; n as usize])?;
            Ok(p)
        }),
        "memcpy" | "memmove" => f(|e| {
            let (d, s, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?);
            let data = read_bytes(e, s, n as usize)?;
            e.mem.write(d, &data)?;
            Ok(d)
        }),
        "memcmp" => f(|e| {
            let (a, b, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)? as usize);
            let (x, y) = (read_bytes(e, a, n)?, read_bytes(e, b, n)?);
            Ok(match x.cmp(&y) {
                std::cmp::Ordering::Less => -1i64 as u64,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            })
        }),
        // ---- 文字列（narrow） ----
        "strlen" => f(|e| cstr_len(e, arg(e, 1)?)),
        "strcpy" => f(|e| {
            let (d, s) = (arg(e, 1)?, arg(e, 2)?);
            let n = cstr_len(e, s)? as usize;
            let v = read_bytes(e, s, n)?;
            write_cstr(e, d, &v)?;
            Ok(d)
        }),
        "strcat" => f(|e| {
            let (d, s) = (arg(e, 1)?, arg(e, 2)?);
            let at = d + cstr_len(e, d)?;
            let n = cstr_len(e, s)? as usize;
            let v = read_bytes(e, s, n)?;
            write_cstr(e, at, &v)?;
            Ok(d)
        }),
        "strncpy" => f(|e| {
            let (d, s, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)? as usize);
            let len = (cstr_len(e, s)? as usize).min(n);
            let mut v = read_bytes(e, s, len)?;
            v.resize(n, 0);
            e.mem.write(d, &v)?;
            Ok(d)
        }),
        "strcmp" | "strncmp" => {
            let limited = name == "strncmp";
            f(move |e| {
            let (a, b) = (arg(e, 1)?, arg(e, 2)?);
            let n = if limited { arg(e, 3)? } else { u64::MAX };
            let mut i = 0;
            while i < n {
                let (x, y) = (e.mem.read_n(a + i, 1)?, e.mem.read_n(b + i, 1)?);
                if x != y {
                    return Ok(if x < y { -1i64 as u64 } else { 1 });
                }
                if x == 0 {
                    break;
                }
                i += 1;
            }
            Ok(0)
            })
        }
        "_stricmp" | "stricmp" => f(|e| icmp(e, arg(e, 1)?, arg(e, 2)?, u64::MAX, false)),
        "_strnicmp" | "strnicmp" => f(|e| icmp(e, arg(e, 1)?, arg(e, 2)?, arg(e, 3)?, false)),
        "strchr" | "strrchr" => {
            let last = name == "strrchr";
            f(move |e| {
                let (s, c) = (arg(e, 1)?, arg(e, 2)? & 0xff);
                let n = cstr_len(e, s)?;
                let mut found = 0;
                for i in 0..=n {
                    if e.mem.read_n(s + i, 1)? == c {
                        found = s + i;
                        if !last {
                            break;
                        }
                    }
                }
                Ok(found)
            })
        }
        "strstr" => f(|e| {
            let (s, t) = (arg(e, 1)?, arg(e, 2)?);
            let hay = read_bytes(e, s, cstr_len(e, s)? as usize)?;
            let needle = read_bytes(e, t, cstr_len(e, t)? as usize)?;
            if needle.is_empty() {
                return Ok(s);
            }
            Ok(hay.windows(needle.len()).position(|w| w == needle.as_slice()).map_or(0, |i| s + i as u64))
        }),
        "toupper" | "towupper" => f(|e| {
            let c = arg(e, 1)? as u32;
            Ok(char::from_u32(c).map_or(c, |ch| ch.to_uppercase().next().unwrap_or(ch) as u32) as u64)
        }),
        "tolower" | "towlower" => f(|e| {
            let c = arg(e, 1)? as u32;
            Ok(char::from_u32(c).map_or(c, |ch| ch.to_lowercase().next().unwrap_or(ch) as u32) as u64)
        }),
        "atoi" | "atol" => f(|e| {
            let s = e.mem.read_cstr(arg(e, 1)?, 64)?;
            let t: String = s.trim_start().chars().enumerate().take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+'))).map(|(_, c)| c).collect();
            Ok(t.parse::<i64>().unwrap_or(0) as u64 & 0xffff_ffff)
        }),
        "_itoa" | "_itoa_s" | "_ltoa" => f(|e| {
            let (v, buf, radix) = (arg(e, 1)? as u32 as i32, arg(e, 2)?, arg(e, 3)?);
            let s = match radix {
                16 => format!("{:x}", v as u32),
                8 => format!("{:o}", v as u32),
                2 => format!("{:b}", v as u32),
                _ => v.to_string(),
            };
            write_cstr(e, buf, s.as_bytes())?;
            Ok(buf)
        }),
        // ---- 文字列（wide） ----
        "wcslen" => f(|e| wstr_len(e, arg(e, 1)?)),
        "wcscpy" | "wcscat" => {
            let cat = name == "wcscat";
            f(move |e| {
                let (d, s) = (arg(e, 1)?, arg(e, 2)?);
                let at = if cat { d + wstr_len(e, d)? * 2 } else { d };
                let n = wstr_len(e, s)?;
                let units: Vec<u16> = (0..n).map(|i| e.mem.read_n(s + i * 2, 2).map(|v| v as u16)).collect::<R<_>>()?;
                write_wide(e, at, &units)?;
                Ok(d)
            })
        }
        "wcscmp" => f(|e| {
            let (a, b) = (arg(e, 1)?, arg(e, 2)?);
            for i in 0.. {
                let (x, y) = (e.mem.read_n(a + i * 2, 2)?, e.mem.read_n(b + i * 2, 2)?);
                if x != y {
                    return Ok(if x < y { -1i64 as u64 } else { 1 });
                }
                if x == 0 {
                    break;
                }
            }
            Ok(0)
        }),
        "_wcsicmp" => f(|e| icmp(e, arg(e, 1)?, arg(e, 2)?, u64::MAX, true)),
        "_wcsnicmp" => f(|e| icmp(e, arg(e, 1)?, arg(e, 2)?, arg(e, 3)?, true)),
        "wcschr" | "wcsrchr" => {
            let last = name == "wcsrchr";
            f(move |e| {
                let (s, c) = (arg(e, 1)?, arg(e, 2)? & 0xffff);
                let n = wstr_len(e, s)?;
                let mut found = 0;
                for i in 0..=n {
                    if e.mem.read_n(s + i * 2, 2)? == c {
                        found = s + i * 2;
                        if !last {
                            break;
                        }
                    }
                }
                Ok(found)
            })
        }
        n if n.starts_with("is") || n.starts_with("_is") => {
            let n = n.to_string();
            f(move |e| Ok(ctype(&n, arg(e, 1)? as u32) as u64))
        }
        // ---- 書式 ----
        "sprintf" | "swprintf" | "_swprintf" | "wsprintfA" | "wsprintfW" => {
            let wide = name.contains('w') || name.ends_with('W');
            f(move |e| {
                let (buf, fmt) = (arg(e, 1)?, arg(e, 2)?);
                let s = format(e, &read_fmt(e, fmt, wide)?, wide, Args::Call(3))?;
                put_out(e, buf, &s, None, wide)
            })
        }
        "_snprintf" | "_snwprintf" | "snprintf" => {
            let wide = name.contains('w');
            f(move |e| {
                let (buf, count, fmt) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?);
                let s = format(e, &read_fmt(e, fmt, wide)?, wide, Args::Call(4))?;
                put_out(e, buf, &s, Some(count), wide)
            })
        }
        "vsprintf" | "_vswprintf" | "vswprintf" => {
            let wide = name.contains('w');
            f(move |e| {
                let (buf, fmt, list) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?);
                let s = format(e, &read_fmt(e, fmt, wide)?, wide, Args::List(list))?;
                put_out(e, buf, &s, None, wide)
            })
        }
        "_vsnprintf" | "_vsnwprintf" | "vsnprintf" => {
            let wide = name.contains('w');
            f(move |e| {
                let (buf, count, fmt, list) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?, arg(e, 4)?);
                let s = format(e, &read_fmt(e, fmt, wide)?, wide, Args::List(list))?;
                put_out(e, buf, &s, Some(count), wide)
            })
        }
        "sscanf" => f(|e| {
            let (s, fmt) = (arg(e, 1)?, arg(e, 2)?);
            let input = read_bytes(e, s, cstr_len(e, s)? as usize)?;
            let fmt = read_bytes(e, fmt, cstr_len(e, fmt)? as usize)?;
            let mut n = 2;
            scan(e, &input, &fmt, move |e| {
                n += 1;
                arg(e, n)
            })
        }),
        // ---- 初期化と終わり ----
        "_initterm" => f(|e| initterm(e, false)),
        "_initterm_e" => f(|e| initterm(e, true)),
        // 終わりの処理は呼ばない（プラグインは閉じるまで残る）。登録した関数を返す
        "_onexit" | "__dllonexit" => f(|e| arg(e, 1)),
        "atexit" => f(|_| Ok(0)),
        "_lock" | "_unlock" | "__clean_type_info_names_internal" | "?_type_info_dtor_internal_method@type_info@@QEAAXXZ" | "_cexit" | "_c_exit" => f(|_| Ok(0)),
        // 例外の表をたどる関数は、エミュレーターが例外を扱わないので呼ばれない（呼ばれたら探し続ける）
        "__CxxFrameHandler3" | "__C_specific_handler" | "__CppXcptFilter" | "__CxxFrameHandler" | "_except_handler4_common" => f(|_| Ok(1)),
        "_CxxThrowException" => stop("C++ の例外が投げられた"),
        "_purecall" => stop("純粋仮想関数が呼ばれた"),
        "?terminate@@YAXXZ" | "abort" => stop("terminate"),
        "_amsg_exit" => stop("_amsg_exit"),
        n if n.starts_with("?_X") => stop("C++ の標準ライブラリの例外（_Xbad_alloc など）"),
        "?_Syserror_map@std@@YAPEBDH@Z" | "?_Winerror_map@std@@YAPEBDH@Z" => f(|_| Ok(0)),
        // ---- ファイル（開けないことにする） ----
        "fopen" | "_wfopen" | "fopen_s" | "_wfopen_s" => f(|_| Ok(0)),
        "fclose" | "fseek" | "_fseeki64" => f(|_| Ok(0)),
        "fread" | "fwrite" => f(|_| Ok(0)),
        "ftell" | "_ftelli64" => f(|_| Ok(-1i64 as u64)),
        _ => None,
    }
}
