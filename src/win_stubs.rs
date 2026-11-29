//! host_stubs.rs に無い Windows の API のスタブ（主に、64 ビットの C のランタイムが初期化で呼ぶもの）。スレッドとイベントは threads.rs
use crate::emu::{Emu, HostFn};
use crate::host_stubs::arg;
use crate::mem::R;

/// 時計の代わり（呼ぶたびに進める。本物の時刻は要らない）
pub(crate) fn tick(e: &mut Emu) -> u64 {
    let t = e.heap_sizes.entry(TICK_KEY).or_insert(0);
    *t += 1000;
    *t as u64
}
/// 時計の今の値（ms。進めない）
pub(crate) fn clock_ms(e: &mut Emu) -> u64 {
    *e.heap_sizes.entry(TICK_KEY).or_insert(0) as u64 / 1000
}
/// 時計を ms だけ進める（スレッドの待ちの期限のため。idle ごとに進める）
pub(crate) fn advance_clock(e: &mut Emu, ms: u64) {
    *e.heap_sizes.entry(TICK_KEY).or_insert(0) += ms as usize * 1000;
}
/// heap_sizes に、確保した番地と重ならない鍵で値を置く（時計、FLS と TLS の値）
const TICK_KEY: u64 = 1;
const SLOT_KEY: u64 = 0x100;
/// TLS の値の上位 32 ビットを入れる所の印（SLOT_KEY の番号に重ねる）
const SLOT_HI: u64 = 1 << 62;

fn ok(v: u64) -> Option<HostFn> {
    Some(Box::new(move |_e: &mut Emu| -> R<u64> { Ok(v) }))
}

/// 知っている import なら、その振る舞いを返す（dll は大文字）
pub fn resolve(dll: &str, name: &str) -> Option<HostFn> {
    if dll != "KERNEL32.DLL" {
        return match (dll, name) {
            ("WINMM.DLL", "timeGetTime") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(tick(e) / 1000 & 0xffff_ffff) })),
            ("OLE32.DLL", "CoInitializeEx" | "OleInitialize") => ok(0),
            // 特別なフォルダー（設定の置き場など）。偽の場所を返す（ファイルは無いので、読み込みは失敗する）
            ("SHELL32.DLL", "SHGetSpecialFolderPathW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                write_wstr(e, arg(e, 2)?, "C:\\vst")?;
                Ok(1)
            })),
            // 同じく偽の場所を、確保した文字列で返す（4 つ目の引数に番地を書く。解放の CoTaskMemFree は何もしない）
            ("SHELL32.DLL", "SHGetKnownFolderPath") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let p = e.mem.alloc(16);
                write_wstr(e, p, "C:\\vst")?;
                let w = if e.bits() == 64 { 8 } else { 4 };
                e.mem.write_n(arg(e, 4)?, w, p)?;
                Ok(0)
            })),
            ("OLE32.DLL", "CoTaskMemFree") => ok(0),
            // 特別なフォルダー（CSIDL）。共有のデータ（0x23）は C:\ProgramData（MeldaProduction は本体の DLL をここから探す）
            ("SHELL32.DLL", "SHGetFolderPathW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let path = match arg(e, 2)? & 0xff {
                    0x23 => "C:\\ProgramData",
                    0x24 => "C:\\Windows",
                    0x26 => "C:\\Program Files",
                    0x2b => "C:\\Program Files\\Common Files",
                    _ => "C:\\vst",
                };
                write_wstr(e, arg(e, 5)?, path)?;
                Ok(0)
            })),
            // GUID（設定の識別などに使う。中身は決まった値でよい）
            ("OLE32.DLL", "CoCreateGuid") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let n = tick(e);
                let p = arg(e, 1)?;
                e.mem.write_n(p, 8, 0x5745_564f_4341_4c00 ^ n)?;
                e.mem.write_n(p + 8, 8, 0x0123_4567_89ab_cdef ^ n.rotate_left(17))?;
                Ok(0)
            })),
            // 文字列か 1 文字（上位が 0）を大文字、小文字にする
            ("USER32.DLL", "CharUpperW" | "CharLowerW") => {
                let upper = name == "CharUpperW";
                Some(Box::new(move |e: &mut Emu| -> R<u64> {
                    let p = arg(e, 1)?;
                    let conv = |c: u32| char::from_u32(c).map_or(c, |ch| if upper { ch.to_uppercase().next().unwrap_or(ch) as u32 } else { ch.to_lowercase().next().unwrap_or(ch) as u32 });
                    if p >> 16 == 0 {
                        return Ok(conv(p as u32) as u64);
                    }
                    for i in 0.. {
                        let c = e.mem.read_n(p + i * 2, 2)? as u32;
                        if c == 0 {
                            break;
                        }
                        e.mem.write_n(p + i * 2, 2, conv(c) as u64 & 0xffff)?;
                    }
                    Ok(p)
                }))
            }
            // メッセージボックスは出さない（内容は記録して、OK を押したことにする）
            ("USER32.DLL", "MessageBoxW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let text = crate::host_stubs::read_wstr(e, arg(e, 2)?).unwrap_or_default();
                eprintln!("[MessageBoxW] {text}");
                Ok(1)
            })),
            // DirectDraw と Direct3D は無い（作れなかったことにする。E_FAIL）。0 を返すと、作られていないオブジェクトを使って止まる
            ("DDRAW.DLL", "DirectDrawCreate" | "DirectDrawCreateEx") | ("D3D9.DLL", "Direct3DCreate9Ex") | ("DSOUND.DLL", "DirectSoundCreate" | "DirectSoundCreate8") => ok(0x8000_4005),
            ("D3D9.DLL", "Direct3DCreate9") => ok(0),
            // Direct2D と DirectWrite も無い（作れなかったことにする）
            ("D2D1.DLL", "D2D1CreateFactory") | ("DWRITE.DLL", "DWriteCreateFactory") => ok(0x8000_4005),
            // GDI+ のビットマップ（画像の読み込み時に作って画素を書くものがある）。中身は [幅, 高さ, 画素の番地] の 3 つの u32 で、描画はしない
            ("GDIPLUS.DLL", "GdipCreateBitmapFromScan0") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let (w, h, stride, scan0, out) = (arg(e, 1)? as u32, arg(e, 2)? as u32, arg(e, 3)? as i32, arg(e, 5)?, arg(e, 6)?);
                let px = if scan0 != 0 && stride > 0 { scan0 } else { e.mem.alloc32((w.max(1) * h.max(1) * 4) as usize) as u64 };
                let b = e.mem.alloc32(12) as u64;
                e.mem.write_n(b, 4, w as u64)?;
                e.mem.write_n(b + 4, 4, h as u64)?;
                e.mem.write_n(b + 8, 4, px)?;
                e.mem.write_n(out, if e.bits() == 64 { 8 } else { 4 }, b)?;
                Ok(0)
            })),
            // BitmapData（幅、高さ、行の長さ、画素の形式、画素の番地、予備）を埋める。範囲の指定は無視して全体を渡す
            ("GDIPLUS.DLL", "GdipBitmapLockBits") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let (b, format, data) = (arg(e, 1)?, arg(e, 4)?, arg(e, 5)?);
                if b == 0 || data == 0 {
                    return Ok(2);
                }
                let (w, h, px) = (e.mem.read_n(b, 4)?, e.mem.read_n(b + 4, 4)?, e.mem.read_n(b + 8, 4)?);
                for (i, v) in [w, h, w * 4, format].into_iter().enumerate() {
                    e.mem.write_n(data + i as u64 * 4, 4, v)?;
                }
                let pw = if e.bits() == 64 { 8 } else { 4 };
                e.mem.write_n(data + 16, pw, px)?;
                Ok(0)
            })),
            ("GDIPLUS.DLL", "GdipGetImageWidth" | "GdipGetImageHeight") => {
                let off = if name.ends_with("Width") { 0 } else { 4 };
                Some(Box::new(move |e: &mut Emu| -> R<u64> {
                    let (b, out) = (arg(e, 1)?, arg(e, 2)?);
                    if b == 0 {
                        return Ok(2);
                    }
                    let v = e.mem.read_n(b + off, 4)?;
                    e.mem.write_n(out, 4, v)?;
                    Ok(0)
                }))
            }
            // GDI+ は描かないが、C++ の new が GdipAlloc で確保するので、本当に確保する（0 を返すと作ったオブジェクトが null になる）
            ("GDIPLUS.DLL", "GdipAlloc") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let n = arg(e, 1)?.max(1) as usize;
                Ok(if e.bits() == 64 { e.mem.alloc(n) } else { e.mem.alloc32(n) as u64 })
            })),
            // ダイアログは出さず、OK（1）が押されたことにする
            ("USER32.DLL", "DialogBoxParamA" | "DialogBoxParamW" | "DialogBoxIndirectParamA" | "DialogBoxIndirectParamW") => ok(1),
            // 通信は使わない。WSAStartup は成功（WSADATA は 0）、ほかは失敗
            ("WS2_32.DLL" | "WSOCK32.DLL", "WSAStartup") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let p = arg(e, 2)?;
                if p != 0 {
                    e.mem.write(p, &[0u8; 400])?;
                    e.mem.write_n(p, 2, 0x202)?;
                }
                Ok(0)
            })),
            ("WS2_32.DLL" | "WSOCK32.DLL", "WSACleanup") => ok(0),
            // バイト順の入れ替え（状態の保存で使うものがある）。序数でも呼ばれる（8 htonl、9 htons、14 ntohl、15 ntohs）
            ("WS2_32.DLL" | "WSOCK32.DLL", "htonl" | "ntohl" | "#8" | "#14") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok((arg(e, 1)? as u32).swap_bytes() as u64) })),
            ("WS2_32.DLL" | "WSOCK32.DLL", "htons" | "ntohs" | "#9" | "#15") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok((arg(e, 1)? as u16).swap_bytes() as u64) })),
            // SystemParametersInfoA、W(種類, uiParam, pvParam, fWinIni)。よく問われる項目だけ答える
            ("USER32.DLL", "SystemParametersInfoA" | "SystemParametersInfoW") => {
                let wide = name.ends_with('W');
                Some(Box::new(move |e: &mut Emu| -> R<u64> {
                    let (action, p) = (arg(e, 1)? as u32, arg(e, 3)?);
                    if p == 0 {
                        return Ok(1);
                    }
                    match action {
                        // SPI_GETNONCLIENTMETRICS: 大きさ（先頭の cbSize）の分を 0 にし、枠や文字の大きさとフォント（LOGFONT）を入れる
                        0x29 => {
                            let size = e.mem.read_n(p, 4)?.clamp(4, 600);
                            e.mem.write(p + 4, &vec![0u8; size as usize - 4])?;
                            // iBorderWidth、iScrollWidth、iScrollHeight、iCaptionWidth、iCaptionHeight
                            for (k, v) in [1u64, 17, 17, 18, 18].iter().enumerate() {
                                e.mem.write_n(p + 4 + k as u64 * 4, 4, *v)?;
                            }
                            // LOGFONT は A が 60 バイト、W が 92 バイト。lfCaptionFont（24）、iSmCaptionWidth、Height、lfSmCaptionFont、iMenuWidth、Height、lfMenuFont、lfStatusFont、lfMessageFont
                            let lf = if wide { 92 } else { 60 };
                            let fonts = [24, 24 + lf + 8, 24 + 2 * lf + 16, 24 + 3 * lf + 16, 24 + 4 * lf + 16];
                            for at in fonts {
                                if at + lf > size {
                                    break;
                                }
                                write_logfont(e, p + at, wide)?;
                            }
                            Ok(1)
                        }
                        // SPI_GETWORKAREA: 画面の作業領域
                        0x30 => {
                            for (k, v) in [0u64, 0, 1920, 1040].iter().enumerate() {
                                e.mem.write_n(p + k as u64 * 4, 4, *v)?;
                            }
                            Ok(1)
                        }
                        // SPI_GETICONTITLELOGFONT
                        0x1f => {
                            write_logfont(e, p, wide)?;
                            Ok(1)
                        }
                        // SPI_GETWHEELSCROLLLINES、SPI_GETWHEELSCROLLCHARS
                        0x68 | 0x6c => {
                            e.mem.write_n(p, 4, 3)?;
                            Ok(1)
                        }
                        // ほかは 4 バイトの 0（オフ）
                        _ => {
                            e.mem.write_n(p, 4, 0)?;
                            Ok(1)
                        }
                    }
                }))
            }
            ("USER32.DLL", "GetKeyboardLayout") => ok(0x0409_0409),
            // RegisterWindowMessage と RegisterClipboardFormat（名前ごとに 0xC000〜の番号）
            ("USER32.DLL", "RegisterWindowMessageA" | "RegisterWindowMessageW" | "RegisterClipboardFormatA" | "RegisterClipboardFormatW") => {
                let wide = name.ends_with('W');
                Some(Box::new(move |e: &mut Emu| -> R<u64> { atom(e, wide) }))
            }
            // LoadStringA、W(hInst, id, buf, 長さ)。自分の DLL の文字列のリソースから。無ければ 0（buf は空にする）
            ("USER32.DLL", "LoadStringA" | "LoadStringW") => {
                let wide = name.ends_with('W');
                Some(Box::new(move |e: &mut Emu| -> R<u64> {
                    let (id, buf, n) = (arg(e, 2)? as u32, arg(e, 3)?, arg(e, 4)? as u32 as usize);
                    let base = if e.image_base == 0 { 0x1000_0000 } else { e.image_base };
                    let s = crate::rsrc::load_string(&e.mem, base, id).unwrap_or(None).unwrap_or_default();
                    if n == 0 {
                        return Ok(0);
                    }
                    if wide {
                        let u: Vec<u16> = s.encode_utf16().take(n - 1).collect();
                        for (k, c) in u.iter().chain([&0]).enumerate() {
                            e.mem.write_n(buf + k as u64 * 2, 2, *c as u64)?;
                        }
                        Ok(u.len() as u64)
                    } else {
                        let b: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).take(n - 1).collect();
                        e.mem.write(buf, &b)?;
                        e.mem.write(buf + b.len() as u64, &[0])?;
                        Ok(b.len() as u64)
                    }
                }))
            }
            // レジストリは空（開けない、値も無い。ERROR_FILE_NOT_FOUND=2）。閉じるのは成功
            ("ADVAPI32.DLL", "RegOpenKeyExA" | "RegOpenKeyExW" | "RegOpenKeyA" | "RegOpenKeyW" | "RegQueryValueExA" | "RegQueryValueExW" | "RegCreateKeyExA" | "RegCreateKeyExW" | "RegEnumKeyExA" | "RegEnumKeyExW" | "RegEnumValueA" | "RegEnumValueW") => ok(2),
            ("ADVAPI32.DLL", "RegCloseKey" | "RegSetValueExA" | "RegSetValueExW" | "RegFlushKey") => ok(0),
            // CharNextA(p)。文字の終わりならそのまま（マルチバイトの 2 バイト目は考えない）
            ("USER32.DLL", "CharNextA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let p = arg(e, 1)?;
                Ok(if p == 0 || e.mem.read_n(p, 1)? == 0 { p } else { p + 1 })
            })),
            ("USER32.DLL", "CharNextW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let p = arg(e, 1)?;
                Ok(if p == 0 || e.mem.read_n(p, 2)? == 0 { p } else { p + 2 })
            })),
            // CharPrevA(start, p)
            ("USER32.DLL", "CharPrevA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
                let (start, p) = (arg(e, 1)?, arg(e, 2)?);
                Ok(if p > start { p - 1 } else { start })
            })),
            // CharUpperA、CharLowerA(p)。上位の 16 ビットが 0 なら 1 文字を変えて返し、そうでなければ文字列をその場で変える
            ("USER32.DLL", "CharUpperA") => Some(Box::new(|e: &mut Emu| -> R<u64> { char_case(e, true) })),
            ("USER32.DLL", "CharLowerA") => Some(Box::new(|e: &mut Emu| -> R<u64> { char_case(e, false) })),
            _ => None,
        };
    }
    match name {
        // ポインターの符号化はしない（そのまま返す）。0 を返すと、ランタイムが壊れた関数ポインターとして終了する
        "EncodePointer" | "DecodePointer" | "EncodeSystemPointer" | "DecodeSystemPointer" => Some(Box::new(|e: &mut Emu| -> R<u64> { arg(e, 1) })),
        "InitializeCriticalSectionAndSpinCount" | "InitializeCriticalSectionEx" | "TryEnterCriticalSection" | "HeapSetInformation" | "FlsFree" | "TlsFree" | "CloseHandle" | "ReleaseMutex" | "IsValidCodePage" | "IsValidLocale" | "SetThreadPriority" | "FlushFileBuffers" => ok(1),
        "InitializeSListHead" | "InitializeSRWLock" | "AcquireSRWLockExclusive" | "ReleaseSRWLockExclusive" | "AcquireSRWLockShared" | "ReleaseSRWLockShared" | "InitializeConditionVariable" | "WakeConditionVariable" | "WakeAllConditionVariable" | "IsDebuggerPresent" | "SetUnhandledExceptionFilter" | "UnhandledExceptionFilter" | "OutputDebugStringW" | "GetThreadPriority" | "InterlockedFlushSList" => ok(0),
        "GetCurrentProcessId" => ok(0x1000),
        // SYSTEMTIME（年、月、曜日、日、時、分、秒、ミリ秒。2 バイトずつ）。日時は決まった値（2026-01-01 12:00:00）に、仮の時計の分を足す
        "GetLocalTime" | "GetSystemTime" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let s = tick(e) / 1_000_000;
            let v = [2026, 1, 4, 1, 12 + (s / 3600 % 12), s / 60 % 60, s % 60, 0];
            for (k, x) in v.iter().enumerate() {
                e.mem.write_n(p + k as u64 * 2, 2, *x)?;
            }
            Ok(0)
        })),
        // VirtualFree は何もしない（成功）
        "VirtualFree" => ok(1),
        // GetLongPathNameA(短い名前, buf, 長さ)。そのまま写す
        "GetLongPathNameA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (src, dst, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)? as u32 as usize);
            let s = e.mem.read_cstr(src, 1024)?;
            if n <= s.len() {
                return Ok(s.len() as u64 + 1);
            }
            e.mem.write(dst, s.as_bytes())?;
            e.mem.write(dst + s.len() as u64, &[0])?;
            Ok(s.len() as u64)
        })),
        // リソース。FindResource(モジュール, 名前, 種類) はデータの項目の番地をハンドルにし、LoadResource と LockResource は中身の番地、SizeofResource は大きさ
        "FindResourceA" | "FindResourceW" | "FindResourceExA" | "FindResourceExW" => {
            let wide = name.ends_with('W');
            let ex = name.contains("Ex");
            Some(Box::new(move |e: &mut Emu| -> R<u64> {
                // FindResourceEx は (モジュール, 種類, 名前, 言語) の順
                let (n, t) = if ex { (arg(e, 3)?, arg(e, 2)?) } else { (arg(e, 2)?, arg(e, 3)?) };
                let base = module_base(e, arg(e, 1)?);
                let name = res_name(e, n, wide)?;
                let ty = res_name(e, t, wide)?;
                Ok(crate::rsrc::find_resource_entry(&e.mem, base, &ty, &name)?.unwrap_or(0))
            }))
        }
        "LoadResource" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let entry = arg(e, 2)?;
            if entry == 0 {
                return Ok(0);
            }
            let base = module_base(e, arg(e, 1)?);
            Ok(base + e.mem.read_n(entry, 4)?)
        })),
        "LockResource" => Some(Box::new(|e: &mut Emu| -> R<u64> { arg(e, 1) })),
        "SizeofResource" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let entry = arg(e, 2)?;
            Ok(if entry == 0 { 0 } else { e.mem.read_n(entry + 4, 4)? })
        })),
        "FreeResource" => ok(0),
        // ファイルには書かないが、書いたことにする（ログを書くプラグインがある）。VSTBRIDGE_CALLS なら中身を出す
        "WriteFile" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (buf, n, done) = (arg(e, 2)?, arg(e, 3)? & 0xffff_ffff, arg(e, 4)?);
            if std::env::var("VSTBRIDGE_CALLS").is_ok() {
                let mut b = vec![0u8; n.min(4096) as usize];
                e.mem.read(buf, &mut b)?;
                eprintln!("[WriteFile] {}", String::from_utf8_lossy(&b).trim_end());
            }
            if done != 0 {
                e.mem.write_n(done, 4, n)?;
            }
            Ok(1)
        })),
        // 共有メモリ（ファイルの写像）。CreateFileMapping(ファイル, 属性, 保護, 大きさの上位, 下位, 名前) は、大きさの分を確保して、その番地をハンドルとして返す。
        // MapViewOfFile(ハンドル, 権限, 位置の上位, 下位, 大きさ) は、その番地に位置を足して返す（同じ名前の写像を開き直すことは考えない）
        "CreateFileMappingA" | "CreateFileMappingW" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let size = (arg(e, 4)? & 0xffff_ffff) << 32 | (arg(e, 5)? & 0xffff_ffff);
            e.heap_alloc(size.clamp(1, 1 << 28) as usize, true)
        })),
        "OpenFileMappingA" | "OpenFileMappingW" => ok(0),
        "MapViewOfFile" | "MapViewOfFileEx" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let off = (arg(e, 3)? & 0xffff_ffff) << 32 | (arg(e, 4)? & 0xffff_ffff);
            Ok(arg(e, 1)? + off)
        })),
        "UnmapViewOfFile" | "FlushViewOfFile" => ok(1),
        // 設定ファイル（.ini）は無いので、既定の値を返す。GetPrivateProfileInt(区分, キー, 既定, ファイル)
        "GetPrivateProfileIntA" | "GetPrivateProfileIntW" => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(arg(e, 3)? & 0xffff_ffff) })),
        "GetProfileIntA" | "GetProfileIntW" => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(arg(e, 3)? & 0xffff_ffff) })),
        // GetPrivateProfileString(区分, キー, 既定, buf, 長さ, ファイル)。既定の文字列を写す
        "GetPrivateProfileStringA" | "GetProfileStringA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (def, buf, n) = (arg(e, 3)?, arg(e, 4)?, arg(e, 5)? as u32 as usize);
            let s = if def == 0 { String::new() } else { e.mem.read_cstr(def, 1 << 16)? };
            if n == 0 {
                return Ok(0);
            }
            let b = &s.as_bytes()[..s.len().min(n - 1)];
            e.mem.write(buf, b)?;
            e.mem.write(buf + b.len() as u64, &[0])?;
            Ok(b.len() as u64)
        })),
        "WritePrivateProfileStringA" | "WritePrivateProfileStringW" | "WriteProfileStringA" => ok(1),
        // アトム（名前ごとに 0xC000〜の番号。消しても番号は残す）
        "GlobalAddAtomA" | "AddAtomA" | "GlobalFindAtomA" | "FindAtomA" => Some(Box::new(|e: &mut Emu| -> R<u64> { atom(e, false) })),
        "GlobalAddAtomW" | "AddAtomW" | "GlobalFindAtomW" | "FindAtomW" => Some(Box::new(|e: &mut Emu| -> R<u64> { atom(e, true) })),
        "GlobalDeleteAtom" | "DeleteAtom" => ok(0),
        // MulDiv(a, b, c)。a × b ÷ c を 64 ビットで計算して四捨五入する（c が 0 なら -1）
        "MulDiv" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (a, b, c) = (arg(e, 1)? as u32 as i32 as i64, arg(e, 2)? as u32 as i32 as i64, arg(e, 3)? as u32 as i32 as i64);
            if c == 0 {
                return Ok(u32::MAX as u64);
            }
            let p = a * b;
            let q = if (p < 0) != (c < 0) { (p - c / 2) / c } else { (p + c / 2) / c };
            Ok(q as i32 as u32 as u64)
        })),
        // LocalAlloc、GlobalAlloc(flags, size)。ヒープと同じ所から取る（LMEM_ZEROINIT=0x40 なら 0 で埋める。動かせるメモリも固定のまま返す）
        "LocalAlloc" | "GlobalAlloc" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (flags, size) = (arg(e, 1)?, arg(e, 2)? as u32 as usize);
            e.heap_alloc(size.max(1), flags & 0x40 != 0)
        })),
        // LocalFree、GlobalFree(ptr)。成功は 0（NULL）
        "LocalFree" | "GlobalFree" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            if p != 0 {
                e.heap_free(p);
            }
            Ok(0)
        })),
        // LocalReAlloc、GlobalReAlloc(ptr, size, flags)。新しく確保して写す
        "LocalReAlloc" | "GlobalReAlloc" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (old, size, flags) = (arg(e, 1)?, arg(e, 2)? as u32 as usize, arg(e, 3)?);
            let n = e.heap_sizes.get(&old).copied().unwrap_or(0).min(size);
            let at = e.heap_alloc(size.max(1), flags & 0x40 != 0)?;
            if n > 0 {
                let mut buf = vec![0u8; n];
                e.mem.read(old, &mut buf)?;
                e.mem.write(at, &buf)?;
            }
            e.heap_free(old);
            Ok(at)
        })),
        "LocalSize" | "GlobalSize" => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(e.heap_sizes.get(&arg(e, 1)?).copied().unwrap_or(0) as u64) })),
        // 動かせるメモリは使わないので、ロックはそのままのポインター
        "GlobalLock" | "LocalLock" => Some(Box::new(|e: &mut Emu| -> R<u64> { arg(e, 1) })),
        "GlobalUnlock" | "LocalUnlock" => ok(1),
        // VirtualQuery(addr, MEMORY_BASIC_INFORMATION*, len)。確保済みで読み書きできる領域とだけ答える（Delphi は自分の場所を調べるのに使う）
        "VirtualQuery" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (addr, info, len) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)?);
            let page = addr & !0xfff;
            let w = if e.bits == 64 { 8 } else { 4 };
            // BaseAddress、AllocationBase、AllocationProtect、RegionSize、State（MEM_COMMIT=0x1000）、Protect（PAGE_EXECUTE_READWRITE=0x40）、Type（MEM_IMAGE=0x1000000）
            let size = if e.bits == 64 { 48 } else { 28 };
            if len < size {
                return Ok(0);
            }
            e.mem.write(info, &vec![0u8; size as usize])?;
            let base = if addr >= e.image_base && e.image_base != 0 { e.image_base } else { page };
            e.mem.write_n(info, w, page)?;
            e.mem.write_n(info + w as u64, w, base)?;
            e.mem.write_n(info + 2 * w as u64, 4, 0x40)?;
            let off = if e.bits == 64 { 24 } else { 12 };
            e.mem.write_n(info + off, w, 0x1000)?;
            e.mem.write_n(info + off + w as u64, 4, 0x1000)?;
            e.mem.write_n(info + off + w as u64 + 4, 4, 0x40)?;
            e.mem.write_n(info + off + w as u64 + 8, 4, 0x100_0000)?;
            Ok(size)
        })),
        "lstrlenA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            Ok(if p == 0 { 0 } else { e.mem.read_cstr(p, 1 << 20)?.len() as u64 })
        })),
        // lstrcpynA(dst, src, n)。最後に 0 を置いて n - 1 文字まで写す
        "lstrcpynA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (dst, src, n) = (arg(e, 1)?, arg(e, 2)?, arg(e, 3)? as u32 as usize);
            if n == 0 {
                return Ok(dst);
            }
            let s = e.mem.read_cstr(src, n - 1)?;
            let b = s.as_bytes();
            let k = b.len().min(n - 1);
            e.mem.write(dst, &b[..k])?;
            e.mem.write(dst + k as u64, &[0])?;
            Ok(dst)
        })),
        "lstrcpyA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (dst, src) = (arg(e, 1)?, arg(e, 2)?);
            let s = e.mem.read_cstr(src, 1 << 20)?;
            e.mem.write(dst, s.as_bytes())?;
            e.mem.write(dst + s.len() as u64, &[0])?;
            Ok(dst)
        })),
        "GetThreadLocale" | "GetSystemDefaultLCID" | "GetUserDefaultLangID" | "GetSystemDefaultLangID" => ok(0x409),
        // GetLocaleInfoA、W(lcid, 種類, buf, 長さ)。英語（米国）のよく問われる項目だけ。長さ 0 なら要る長さ（0 終わりを含む）を返す
        "GetLocaleInfoA" | "GetLocaleInfoW" => {
            let wide = name.ends_with('W');
            Some(Box::new(move |e: &mut Emu| -> R<u64> {
                let (ty, buf, n) = (arg(e, 2)? & 0xffff, arg(e, 3)?, arg(e, 4)? as u32 as u64);
                let v = locale_info(ty);
                let len = v.len() as u64 + 1;
                if n == 0 {
                    return Ok(len);
                }
                if n < len {
                    return Ok(0);
                }
                if wide {
                    for (k, c) in v.encode_utf16().chain([0]).enumerate() {
                        e.mem.write_n(buf + k as u64 * 2, 2, c as u64)?;
                    }
                } else {
                    e.mem.write(buf, v.as_bytes())?;
                    e.mem.write(buf + v.len() as u64, &[0])?;
                }
                Ok(len)
            }))
        }
        "GetCurrentThread" => ok(u64::MAX - 1),
        "GetUserDefaultLCID" => ok(0x409),
        // 複数の待ちはすぐ戻る（WAIT_OBJECT_0）。ミューテックスなどは偽のハンドル（イベントと 1 つの待ちは threads.rs）
        "WaitForMultipleObjects" => ok(0),
        "CreateMutexW" | "CreateMutexA" | "CreateSemaphoreW" => ok(0x200),
        "GetSystemTimeAsFileTime" | "GetSystemTimePreciseAsFileTime" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let t = 0x01DC_0000_0000_0000 + tick(e);
            e.mem.write_n(arg(e, 1)?, 8, t)?;
            Ok(0)
        })),
        "QueryPerformanceCounter" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let t = tick(e);
            e.mem.write_n(arg(e, 1)?, 8, t)?;
            Ok(1)
        })),
        "QueryPerformanceFrequency" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            e.mem.write_n(arg(e, 1)?, 8, 10_000_000)?;
            Ok(1)
        })),
        "GetTickCount64" => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(tick(e) / 1000) })),
        // FLS と TLS（スレッドは 1 つなので、番号ごとの値を 1 つ持つだけ）。0 番は使わない（失敗の値と紛れる）
        "FlsAlloc" | "TlsAlloc" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let n = e.heap_sizes.entry(SLOT_KEY).or_insert(0);
            *n += 1;
            Ok(*n as u64)
        })),
        // 値は下位と上位の 32 ビットに分けて持つ（wasm では usize が 32 ビットなので、64 ビットのポインターが切れないように）
        "FlsGetValue" | "TlsGetValue" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let k = SLOT_KEY + 1 + arg(e, 1)?;
            let lo = e.heap_sizes.get(&k).copied().unwrap_or(0) as u64 & 0xffff_ffff;
            let hi = e.heap_sizes.get(&(k | SLOT_HI)).copied().unwrap_or(0) as u64 & 0xffff_ffff;
            Ok(hi << 32 | lo)
        })),
        "FlsSetValue" | "TlsSetValue" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let k = SLOT_KEY + 1 + arg(e, 1)?;
            let v = arg(e, 2)?;
            e.heap_sizes.insert(k, (v & 0xffff_ffff) as usize);
            e.heap_sizes.insert(k | SLOT_HI, (v >> 32) as usize);
            Ok(1)
        })),
        "HeapSize" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 3)?;
            Ok(e.heap_sizes.get(&p).map(|&s| s as u64).unwrap_or(u64::MAX))
        })),
        "GetModuleHandleExW" | "GetModuleHandleExA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let out = arg(e, 3)?;
            if out != 0 {
                let base = e.image_base;
                e.mem.write_n(out, 8, base)?;
            }
            Ok(1)
        })),
        // STARTUPINFO は 32 ビットで 68 バイト、64 ビットで 104 バイト（大きく書くと、32 ビットでは呼んだ側のスタックを壊す）
        "GetStartupInfoW" | "GetStartupInfoA" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let size = if e.bits == 64 { 104 } else { 68 };
            e.mem.write(p, &vec![0u8; size])?;
            e.mem.write_n(p, 4, size as u64)?;
            Ok(0)
        })),
        // SYSTEM_INFO（ページは 4KB、確保の単位は 64KB、CPU は 1 つ）
        "GetSystemInfo" | "GetNativeSystemInfo" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let (w, arch, ty) = if e.bits() == 64 { (8, 9, 8664) } else { (4, 0, 586) };
            e.mem.write(p, &vec![0u8; 16 + 5 * w])?;
            e.mem.write_n(p, 2, arch)?;
            e.mem.write_n(p + 4, 4, 0x1000)?;
            e.mem.write_n(p + 8, w, 0x1_0000)?;
            e.mem.write_n(p + 8 + w as u64, w, 0x7ffe_ffff)?;
            e.mem.write_n(p + 8 + 2 * w as u64, w, 1)?;
            let q = p + 8 + 3 * w as u64;
            e.mem.write_n(q, 4, 1)?;
            e.mem.write_n(q + 4, 4, ty)?;
            e.mem.write_n(q + 8, 4, 0x1_0000)?;
            e.mem.write_n(q + 12, 2, 6)?;
            Ok(0)
        })),
        // ファイルは 1 つも無いことにする（INVALID_FILE_ATTRIBUTES、INVALID_HANDLE_VALUE）
        "GetFileAttributesW" | "GetFileAttributesA" => ok(0xffff_ffff),
        "CreateFileW" | "CreateFileA" | "FindFirstFileW" | "FindFirstFileA" | "FindFirstFileExW" => ok(u64::MAX),
        "GetFileAttributesExW" | "FindNextFileW" | "FindClose" | "GetLocaleInfoW" | "GetLocaleInfoEx" | "GetLocaleInfoA" => ok(0),
        "GetCurrentDirectoryW" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (len, buf) = (arg(e, 1)? as u32, arg(e, 2)?);
            if len < 4 || buf == 0 {
                return Ok(4);
            }
            write_wstr(e, buf, "C:\\")?;
            Ok(3)
        })),
        "GetCommandLineW" => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(e.mem.alloc32(16) as u64) })),
        "GetModuleFileNameW" => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // GetModuleFileNameW(h, buf, size)。偽の場所を返す
            let buf = arg(e, 2)?;
            let path: Vec<u8> = "C:\\plugin.dll\0".encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
            e.mem.write(buf, &path)?;
            Ok(13)
        })),
        _ => None,
    }
}

/// ワイド文字の文字列を 0 で終えて書く
fn write_wstr(e: &mut Emu, p: u64, s: &str) -> R<()> {
    let b: Vec<u8> = s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect();
    e.mem.write(p, &b)
}

/** CharUpperA、CharLowerA の中身（ASCII だけを変える） */
fn char_case(e: &mut Emu, upper: bool) -> R<u64> {
    let p = arg(e, 1)?;
    let conv = |c: u8| if upper { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
    if p >> 16 == 0 {
        return Ok(conv(p as u8) as u64);
    }
    let s = e.mem.read_cstr(p, 1 << 20)?;
    let b: Vec<u8> = s.bytes().map(conv).collect();
    e.mem.write(p, &b)?;
    Ok(p)
}

/** GetLocaleInfo の値（英語（米国）。知らない項目は "0"） */
fn locale_info(ty: u64) -> &'static str {
    match ty {
        0x01 => "0409",
        0x02 | 0x1001 => "English",
        0x03 => "ENU",
        0x04 => "English",
        0x05 | 0x06 => "United States",
        0x07 => "USA",
        0x0b => "437",
        0x0c | 0x0e => ",",
        0x0f => ".",
        0x1004 => "1252",
        0x1d => "/",
        0x1e => ":",
        0x1f => "M/d/yyyy",
        0x20 => "dddd, MMMM d, yyyy",
        0x14 => "$",
        0x15 => ".",
        0x16 => ",",
        0x28 => "AM",
        0x29 => "PM",
        _ => "0",
    }
}

/** 名前（1 番目の引数）ごとの 0xC000〜の番号。同じ名前には同じ番号。整数のアトム（0xC000 未満の値）はそのまま */
fn atom(e: &mut Emu, wide: bool) -> R<u64> {
    let p = arg(e, 1)?;
    if p < 0xC000 {
        return Ok(p);
    }
    let name = if wide { crate::host_stubs::read_wstr(e, p)? } else { e.mem.read_cstr(p, 256)? }.to_ascii_uppercase();
    let key = format!("ATOM:{name}");
    let idx = match e.loaded.iter().position(|n| *n == key) {
        Some(i) => i,
        None => {
            e.loaded.push(key);
            e.loaded.len() - 1
        }
    };
    Ok(0xC000 + idx as u64)
}

/** LOGFONT（A は 60 バイト、W は 92 バイト）に、高さ -12 の Tahoma を書く */
fn write_logfont(e: &mut Emu, p: u64, wide: bool) -> R<()> {
    let size = if wide { 92 } else { 60 };
    e.mem.write(p, &vec![0u8; size])?;
    e.mem.write_n(p, 4, (-12i32) as u32 as u64)?;
    // lfWeight（FW_NORMAL）、lfCharSet（DEFAULT_CHARSET=1）
    e.mem.write_n(p + 16, 4, 400)?;
    e.mem.write_n(p + 23, 1, 1)?;
    let face = "Tahoma";
    if wide {
        for (k, c) in face.encode_utf16().enumerate() {
            e.mem.write_n(p + 28 + k as u64 * 2, 2, c as u64)?;
        }
    } else {
        e.mem.write(p + 28, face.as_bytes())?;
    }
    Ok(())
}

/** モジュールのハンドルの番地（0 か偽のハンドルなら自分の DLL） */
fn module_base(e: &Emu, h: u64) -> u64 {
    if h == 0 || (0x7000_0000..0x8000_0000).contains(&h) {
        if e.image_base == 0 { 0x1000_0000 } else { e.image_base }
    } else {
        h
    }
}

/** リソースの名前か種類（0x10000 未満は数字の ID、ほかは文字列。"#123" も数字） */
fn res_name(e: &Emu, p: u64, wide: bool) -> R<crate::rsrc::ResName> {
    if p < 0x10000 {
        return Ok(crate::rsrc::ResName::Id(p as u32));
    }
    let s = if wide { crate::host_stubs::read_wstr(e, p)? } else { e.mem.read_cstr(p, 256)? };
    Ok(match s.strip_prefix('#').and_then(|n| n.parse().ok()) {
        Some(id) => crate::rsrc::ResName::Id(id),
        None => crate::rsrc::ResName::Name(s),
    })
}
