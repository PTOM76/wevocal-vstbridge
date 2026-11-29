//! 32 ビットの DLL が import する Windows の API のうち、音の処理の確かめに要る最小限をスタブで用意する。
//! Windows の API はほとんど stdcall（呼ばれた側が引数を片付ける）なので、API ごとの引数の数を表で持つ。
//! 用意していない関数は unknown() の既定の動き（0 を返すだけ。本物の処理はしない）に回す
use crate::emu::{Emu, HostFn};
use crate::mem::R;

/// n 番目の引数（1 始まり）を読む。ホストの関数が呼ばれる時点では、戻り先はもう pop 済み（emu.rs の try_thunk）。
/// 32 ビットは stdcall で、esp が 1 番目の引数を指す。64 ビットは rcx、rdx、r8、r9 のあと、シャドウ領域（32 バイト）の後ろのスタック
pub(crate) fn arg(e: &Emu, n: u64) -> R<u64> {
    let sp = e.cpu.regs[crate::cpu::RSP];
    if e.bits == 64 {
        return match n {
            1 => Ok(e.cpu.regs[1]),
            2 => Ok(e.cpu.regs[2]),
            3 => Ok(e.cpu.regs[8]),
            4 => Ok(e.cpu.regs[9]),
            _ => e.mem.read_n(sp + 0x20 + (n - 5) * 8, 8),
        };
    }
    e.mem.read_n(sp + (n - 1) * 4, 4)
}

/// stdcall の API の引数の数。載っていないものは 0（片付けなし）。Windows の公開されている関数の仕様どおり
pub fn arg_count(name: &str) -> u64 {
    match name {
        "TlsAlloc" | "GetOEMCP" | "GetACP" | "GetCurrentThreadId" | "GetCurrentProcess" | "GetLastError" | "GetVersion" | "GetCommandLineA" | "GetTickCount" | "GetEnvironmentStrings" | "GetEnvironmentStringsW" => 0,
        "LoadLibraryA" | "GetModuleHandleA" | "FreeLibrary" | "TlsGetValue" | "TlsFree" | "Sleep" | "EnterCriticalSection" | "LeaveCriticalSection" | "DeleteCriticalSection" | "InitializeCriticalSection" | "InterlockedIncrement"
        | "InterlockedDecrement" | "SetLastError" | "GetStdHandle" | "SetHandleCount" | "SetUnhandledExceptionFilter" | "GetVersionExA" | "GetStartupInfoA" | "HeapDestroy" | "CloseHandle" | "FlushFileBuffers" | "GetFileType"
        | "ExitProcess" | "FreeEnvironmentStringsA" | "FreeEnvironmentStringsW" | "IsProcessorFeaturePresent" | "GetModuleHandleW" | "SetErrorMode" | "lstrlenA" | "OutputDebugStringA" | "GetSystemInfo" | "QueryPerformanceCounter" | "QueryPerformanceFrequency" | "GetSystemTimeAsFileTime" | "GetTickCount64" | "DisableThreadLibraryCalls" => 1,
        "GetProcAddress" | "TlsSetValue" | "TerminateProcess" | "GetCPInfo" | "SetStdHandle" => 2,
        "HeapAlloc" | "HeapFree" | "IsBadWritePtr" | "IsBadReadPtr" | "GetEnvironmentVariableA" | "GetModuleFileNameA" | "VirtualFree" | "HeapCreate" => 3,
        "VirtualAlloc" | "RaiseException" | "SetFilePointer" | "HeapReAlloc" | "RtlUnwind" => 4,
        "WriteFile" | "GetStringTypeA" => 5,
        "GetStringTypeW" => 4,
        "LCMapStringA" | "LCMapStringW" | "MultiByteToWideChar" => 6,
        "WideCharToMultiByte" => 8,
        // KERNEL32 の足りないもの
        "GlobalFree" | "GlobalLock" | "GlobalUnlock" | "GlobalSize" | "FreeLibrary" | "TlsFree" | "SetUnhandledExceptionFilter" | "LocalFree" | "LocalSize" | "LocalLock" | "LocalUnlock" => 1,
        "LocalAlloc" | "GlobalAlloc" | "lstrcpyA" => 2,
        "CharNextA" | "CharNextW" | "CharUpperA" | "CharLowerA" | "RegCloseKey" | "RegFlushKey" => 1,
        "CharPrevA" => 2,
        "GetLocaleInfoA" | "GetLocaleInfoW" => 4,
        "LoadLibraryW" => 1,
        "LoadLibraryExA" | "LoadLibraryExW" => 3,
        "LoadStringA" | "LoadStringW" => 4,
        "MulDiv" => 3,
        "SystemParametersInfoA" | "SystemParametersInfoW" => 4,
        "GetKeyboardLayout" => 1,
        "GetSystemTimePreciseAsFileTime" => 1,
        "DirectDrawCreate" | "DirectSoundCreate" | "DirectSoundCreate8" => 3,
        "DirectDrawCreateEx" => 4,
        "Direct3DCreate9" => 1,
        "Direct3DCreate9Ex" => 2,
        "DialogBoxParamA" | "DialogBoxParamW" | "DialogBoxIndirectParamA" | "DialogBoxIndirectParamW" | "CreateDialogParamA" | "CreateDialogParamW" | "CreateDialogIndirectParamA" | "CreateDialogIndirectParamW" => 5,
        "GetSystemTime" => 1,
        "WSAStartup" => 2,
        "htonl" | "ntohl" | "htons" | "ntohs" | "#8" | "#9" | "#14" | "#15" => 1,
        "GetLongPathNameA" | "GetLongPathNameW" => 3,
        "LCMapStringEx" => 9,
        "CompareStringEx" => 9,
        "FindResourceExA" | "FindResourceExW" => 4,
        "CreateFileMappingW" => 6,
        "OpenFileMappingA" | "OpenFileMappingW" => 3,
        "MapViewOfFileEx" => 6,
        "UnmapViewOfFile" => 1,
        "FlushViewOfFile" => 2,
        "GetPrivateProfileIntW" => 4,
        "GetProfileIntA" | "GetProfileIntW" => 3,
        "GetPrivateProfileStringA" => 6,
        "GetProfileStringA" => 5,
        "WritePrivateProfileStringW" => 4,
        "WriteProfileStringA" => 3,
        // 未対応（0 を返す）でも、32 ビットでは引数を取り除かないとスタックがずれるので、数だけ持つ（Win32 の定義どおり。GDI+、ネットワークなどは除く）
        "BringWindowToTop" | "CancelIo" | "ChooseColorA" | "ClosePrinter" | "CoCreateGuid" | "CoInitialize" | "CoTaskMemAlloc" | "CreateHalftonePalette" | "CreateIconIndirect" | "DeleteEnhMetaFile" | "DeleteFileW" | "DestroyCursor" | "DestroyIcon" | "DestroyMenu" | "DrawMenuBar" | "ExitThread" | "FreeResource" | "GetClipboardData" | "GetDriveTypeW" | "GetKeyState" | "GetKeyboardLayoutNameA" | "GetKeyboardState" | "GetLastActivePopup" | "GetLocalTime" | "GetMenu" | "GetMenuItemCount" | "GetNumaHighestNodeNumber" | "GetOpenFileNameA" | "GetOpenFileNameW" | "GetSaveFileNameA" | "GetSaveFileNameW" | "GetSysColor" | "GetTimeZoneInformation" | "GetTopWindow" | "GetVersionExW" | "GetWindowDC" | "GetWindowTextLengthW" | "GlobalHandle" | "InitCommonControlsEx" | "InterlockedPopEntrySList" | "IsClipboardFormatAvailable" | "IsIconic" | "IsRectEmpty" | "IsWindowEnabled" | "IsWindowUnicode" | "IsZoomed" | "LockResource" | "MessageBeep" | "OpenClipboard" | "PostQuitMessage" | "QueryDepthSList" | "RemoveDirectoryW" | "SaveDC" | "SetActiveWindow" | "SetEndOfFile" | "SetForegroundWindow" | "SetThreadLocale" | "ShowCaret" | "SysFreeString" | "UnrealizeObject" | "UnregisterWait" | "VariantClear" | "VariantInit" | "_TrackMouseEvent" | "timeBeginPeriod" | "timeKillEvent" | "SHGetMalloc" | "SHBrowseForFolderW" | "DisconnectNamedPipe" | "ReleaseStgMedium" | "PathStripToRootW" | "ImmGetContext" | "freeaddrinfo" => 1,
        "ActivateKeyboardLayout" | "CharLowerBuffA" | "CharToOemA" | "ClientToScreen" | "CreateDirectoryW" | "EnableWindow" | "EndDialog" | "EnumSystemLocalesW" | "EnumWindows" | "EqualRect" | "FindNextFileA" | "FindWindowA" | "FindWindowW" | "FreeLibraryAndExitThread" | "GetAncestor" | "GetBrushOrgEx" | "GetClassLongA" | "GetClipBox" | "GetClipRgn" | "GetConsoleMode" | "GetCurrentPositionEx" | "GetDCOrgEx" | "GetErrorInfo" | "GetFileSizeEx" | "GetFileVersionInfoSizeA" | "GetHGlobalFromStream" | "GetIconInfo" | "GetKeyboardLayoutList" | "GetLogicalDriveStringsW" | "GetLogicalProcessorInformation" | "GetMenuItemID" | "GetPropA" | "GetScrollPos" | "GetSubMenu" | "GetSystemDirectoryW" | "GetSystemMenu" | "GetTempPathW" | "GetUserNameW" | "GetWindow" | "GetWindowOrgEx" | "GetWindowPlacement" | "InterlockedExchange" | "InterlockedPushEntrySList" | "IsChild" | "IsDialogMessageA" | "IsDialogMessageW" | "LoadKeyboardLayoutA" | "LoadResource" | "MapVirtualKeyA" | "MapVirtualKeyW" | "MoveFileW" | "OemToCharA" | "RectVisible" | "RemovePropA" | "RestoreDC" | "ScreenToClient" | "SelectClipRgn" | "SetCaretPos" | "SetClipboardData" | "SetEnvironmentVariableA" | "SetEnvironmentVariableW" | "SetFileAttributesW" | "SetMenu" | "SetMenuInfo" | "SetParent" | "SetPriorityClass" | "SetROP2" | "SetThreadAffinityMask" | "SetWindowPlacement" | "SetWindowTextA" | "ShowOwnedPopups" | "SizeofResource" | "SysAllocStringLen" | "TerminateThread" | "UnregisterWaitEx" | "VariantCopy" | "WindowFromPoint" | "SHGetPathFromIDListA" | "SHGetPathFromIDListW" | "StringFromCLSID" | "ConnectNamedPipe" | "CopyEnhMetaFileA" | "SetEnhMetaFileBits" | "OleSetContainedObject" | "UrlIsA" | "Shell_NotifyIconW" | "ImmReleaseContext" | "ImmSetCandidateWindow" => 2,
        "AddFontResourceExW" | "AttachThreadInput" | "CheckMenuItem" | "CopyFileW" | "CreateStreamOnHGlobal" | "DeleteMenu" | "DeleteTimerQueueTimer" | "EnableMenuItem" | "EnableScrollBar" | "EnumThreadWindows" | "ExtCreateRegion" | "FindResourceA" | "FindResourceW" | "FrameRect" | "GetBitmapBits" | "GetClassInfoA" | "GetClassNameA" | "GetClassNameW" | "GetDCEx" | "GetEnhMetaFileBits" | "GetEnhMetaFileHeader" | "GetEnhMetaFilePaletteEntries" | "GetFileTitleA" | "GetKeyNameTextA" | "GetMenuState" | "GetObjectW" | "GetOutlineTextMetricsW" | "GetPixel" | "GetProcessAffinityMask" | "GetRegionData" | "GetScrollInfo" | "GetWindowTextA" | "GetWindowTextW" | "InflateRect" | "IntersectRect" | "OffsetRect" | "PlayEnhMetaFile" | "Polyline" | "PtInRect" | "PtInRegion" | "ReleaseSemaphore" | "RemoveMenu" | "SetClassLongA" | "SetPropA" | "ShowScrollBar" | "SysReAllocStringLen" | "mmioSeek" | "SafeArrayCreate" | "SafeArrayGetLBound" | "SafeArrayGetUBound" | "SafeArrayPtrOfIndex" | "CreateSymbolicLinkW" | "ExtractAssociatedIconW" => 3,
        "AdjustWindowRectEx" | "AppendMenuA" | "AppendMenuW" | "CallNextHookEx" | "CreateCaret" | "DefMDIChildProcA" | "DrawEdge" | "DrawFrameControl" | "DrawIcon" | "EnumCalendarInfoA" | "FindWindowExW" | "GetDIBColorTable" | "GetFileVersionInfoA" | "GetFullPathNameA" | "GetMenuItemInfoA" | "GetMessageW" | "GetOverlappedResult" | "GetPaletteEntries" | "GetPrivateProfileIntA" | "GetScrollRange" | "GetTextExtentPoint32A" | "InsertMenuItemA" | "MessageBoxA" | "MessageBoxW" | "SendMessageA" | "SendMessageW" | "SetBrushOrgEx" | "SetDIBColorTable" | "SetFileTime" | "SetLayeredWindowAttributes" | "SetMenuItemInfoA" | "SetMenuItemInfoW" | "SetPixel" | "SetScrollInfo" | "SetScrollPos" | "SetViewportOrgEx" | "SetWindowOrgEx" | "SignalObjectAndWait" | "VariantChangeType" | "VerQueryValueA" | "VirtualProtect" | "WinHelpA" | "WritePrivateProfileStringA" | "SHGetSpecialFolderPathA" | "ChangeTimerQueueTimer" | "SetWinMetaFileBits" | "DragQueryFileW" | "DoDragDrop" | "ImmNotifyIME" | "ImmGetCompositionStringW" | "HtmlHelpA" | "getaddrinfo" => 4,
        "CallWindowProcA" | "CallWindowProcW" | "DefFrameProcA" | "DrawTextW" | "Ellipse" | "EnumFontFamiliesExW" | "ExcludeClipRect" | "GetDiskFreeSpaceA" | "GetMenuStringA" | "GetStringTypeExA" | "GetThreadTimes" | "GetWinMetaFileBits" | "InsertMenuA" | "IntersectClipRect" | "MapViewOfFile" | "ReadConsoleW" | "ReadFile" | "Rectangle" | "ScrollWindow" | "SetFilePointerEx" | "SetRect" | "SetScrollRange" | "VariantChangeTypeEx" | "WriteConsoleA" | "WriteConsoleW" | "timeSetEvent" | "SHGetFolderPathA" | "PathRelativePathToA" => 5,
        "CompareStringA" | "CompareStringW" | "CreateDIBitmap" | "CreateFileMappingA" | "FindFirstFileExA" | "GetDateFormatA" | "GetDateFormatW" | "GetTimeFormatW" | "MoveWindow" | "PatBlt" | "RegisterWaitForSingleObject" | "ShellExecuteA" | "ShellExecuteW" | "ToUnicode" | "ReplaceFileW" => 6,
        "CreateIcon" | "CreateTimerQueueTimer" | "DuplicateHandle" | "FormatMessageA" | "FormatMessageW" | "GetDIBits" | "SendMessageTimeoutW" | "TrackPopupMenu" | "OleCreate" => 7,
        "DeviceIoControl" | "GetVolumeInformationW" => 8,
        "DrawIconEx" | "UpdateLayeredWindow" => 9,
        "StretchBlt" => 11,
        "MaskBlt" => 12,
        "CreateFontA" => 14,
        "RegisterWindowMessageA" | "RegisterWindowMessageW" | "RegisterClipboardFormatA" | "RegisterClipboardFormatW" | "GlobalAddAtomA" | "GlobalAddAtomW" | "AddAtomA" | "AddAtomW" | "GlobalFindAtomA" | "GlobalFindAtomW" | "FindAtomA" | "FindAtomW" | "GlobalDeleteAtom" | "DeleteAtom" => 1,
        "LoadIconA" => 2,
        // 実装済みで、32 ビットで取り除く引数の数が無かったもの（Win32 の定義どおり）
        "AcquireSRWLockExclusive" | "AcquireSRWLockShared" | "CoTaskMemFree" | "CreateFontIndirectW" | "CreateRectRgnIndirect" | "DecodePointer" | "DecodeSystemPointer" | "DispatchMessageW" | "EncodePointer" | "EncodeSystemPointer" | "FindClose" | "FlsAlloc" | "FlsFree" | "FlsGetValue" | "GetDpiForWindow" | "GetFileAttributesA" | "GetFileAttributesW" | "GetNativeSystemInfo" | "GetStartupInfoW" | "GetThreadPriority" | "InitializeConditionVariable" | "InitializeSListHead" | "InitializeSRWLock" | "InterlockedFlushSList" | "IsBadCodePtr" | "IsValidCodePage" | "IsWindow" | "IsWindowVisible" | "OutputDebugStringW" | "RegisterClassExA" | "RegisterClassExW" | "RegisterClassW" | "ReleaseMutex" | "ReleaseSRWLockExclusive" | "ReleaseSRWLockShared" | "RemoveFontMemResourceEx" | "SetCapture" | "SetFocus" | "TrackMouseEvent" | "TranslateMessage" | "TryEnterCriticalSection" | "UnhandledExceptionFilter" | "UpdateWindow" | "WakeAllConditionVariable" | "WakeConditionVariable" | "CreatePalette" | "RealizePalette" => 1,
        "CoInitializeEx" | "FindFirstFileA" | "FindFirstFileW" | "FindNextFileW" | "FlsSetValue" | "GetClientRect" | "GetCurrentDirectoryW" | "GetDeviceCaps" | "GetMonitorInfoA" | "GetMonitorInfoW" | "GetRgnBox" | "GetTextMetricsA" | "GetTextMetricsW" | "GetWindowInfo" | "GetWindowLongPtrA" | "GetWindowLongPtrW" | "GetWindowLongW" | "GetWindowThreadProcessId" | "InitializeCriticalSectionAndSpinCount" | "IsValidLocale" | "LoadCursorW" | "LoadIconW" | "MonitorFromRect" | "MonitorFromWindow" | "SetGraphicsMode" | "SetMapMode" | "SetMapperFlags" | "SetStretchBltMode" | "SetThreadPriority" | "SetWindowTextW" | "ShowWindow" | "UnregisterClassW" | "ValidateRect" => 2,
        "CreateMutexA" | "CreateMutexW" | "GetFileAttributesExW" | "GetKerningPairsA" | "GetKerningPairsW" | "GetModuleFileNameW" | "GetModuleHandleExA" | "GetModuleHandleExW" | "GetUpdateRgn" | "HeapSize" | "InitializeCriticalSectionEx" | "InvalidateRect" | "MonitorFromPoint" | "SetWindowLongPtrA" | "SetWindowLongPtrW" | "SetWindowLongW" | "SelectPalette" => 3,
        "AddFontMemResourceEx" | "CombineRgn" | "CreateRectRgn" | "CreateSemaphoreW" | "DefWindowProcW" | "EnumDisplayMonitors" | "GetLocaleInfoEx" | "HeapSetInformation" | "PostMessageA" | "PostMessageW" | "RedrawWindow" | "SHGetKnownFolderPath" | "SHGetSpecialFolderPathW" | "WaitForMultipleObjects" | "GetSystemPaletteEntries" => 4,
        "GetGlyphIndicesW" | "PeekMessageW" => 5,
        "CreateDIBSection" | "FindFirstFileExW" => 6,
        "CreateFileA" | "CreateFileW" | "GetGlyphOutlineW" | "SetWindowPos" => 7,
        "CreateWindowExW" | "SetDIBitsToDevice" => 12,
        "StretchDIBits" => 13,
        "RegOpenKeyA" | "RegOpenKeyW" => 3,
        "RegOpenKeyExA" | "RegOpenKeyExW" => 5,
        "RegQueryValueExA" | "RegQueryValueExW" | "RegSetValueExA" | "RegSetValueExW" => 6,
        "RegCreateKeyExA" | "RegCreateKeyExW" => 9,
        "RegEnumKeyExA" | "RegEnumKeyExW" | "RegEnumValueA" | "RegEnumValueW" => 8,
        "LocalReAlloc" | "GlobalReAlloc" | "VirtualQuery" | "lstrcpynA" => 3,
        "GetThreadLocale" | "GetSystemDefaultLCID" | "GetUserDefaultLangID" | "GetSystemDefaultLangID" => 0,
        "VirtualFree" => 3,
        // スレッドとイベント（threads.rs）
        "SwitchToThread" => 0,
        "ResumeThread" | "SetEvent" | "ResetEvent" => 1,
        "GetExitCodeThread" | "WaitForSingleObject" | "SleepEx" => 2,
        "WaitForSingleObjectEx" | "SleepConditionVariableSRW" => 3,
        "CreateEventW" | "CreateEventA" | "CreateEventExW" | "CreateEventExA" | "SleepConditionVariableCS" => 4,
        "CreateThread" => 6,
        _ => crate::win32_args::gui_arg_count(name).or_else(|| crate::win32_args::gdiplus_arg_count(name)).unwrap_or(0),
    }
}

/// 知っている import なら、その振る舞いのホスト関数を返す（dll の大文字小文字は気にしない）
pub fn resolve(dll: &str, name: &str) -> Option<HostFn> {
    let mut dll = dll.to_ascii_uppercase();
    // C のランタイム（crt.rs）
    if crate::crt::is_crt(&dll) {
        if let Some(f) = crate::crt::resolve(name) {
            return Some(f);
        }
    }
    // API セット（api-ms-win-core-…）と KERNELBASE の関数は KERNEL32 と同じものとして扱う（新しい C のランタイムは GetProcAddress でこちらから引く）
    if dll.starts_with("API-MS-WIN-") || dll.starts_with("KERNELBASE") {
        dll = "KERNEL32.DLL".into();
    }
    if dll == "KERNEL32.DLL" {
        if let Some(f) = crate::threads::resolve(name) {
            return Some(f);
        }
    }
    match (dll.as_str(), name) {
        // LoadLibrary(name)。本物の読み込みはせず、名前を覚えて偽のハンドルを返す（GetProcAddress で名前に戻す）
        // ホストが中身を渡した DLL（extra_dlls）は本物として読み込む
        ("KERNEL32.DLL", "LoadLibraryA" | "LoadLibraryExA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let name = e.mem.read_cstr(arg(e, 1)?, 260)?;
            if let Some(h) = load_extra(e, &name)? {
                return Ok(h);
            }
            Ok(fake_module(e, &name))
        })),
        ("KERNEL32.DLL", "LoadLibraryW" | "LoadLibraryExW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let name = read_wstr(e, arg(e, 1)?)?;
            if let Some(h) = load_extra(e, &name)? {
                return Ok(h);
            }
            Ok(fake_module(e, &name))
        })),
        ("KERNEL32.DLL", "FreeLibrary") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(1) })),
        ("KERNEL32.DLL", "OutputDebugStringA" | "OutputDebugStringW") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        // FoldStringW(flags, src, srclen, dst, dstlen)。変換はせず写す（dstlen が 0 なら要る長さ）
        ("KERNEL32.DLL", "FoldStringW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (src, len, dst, cap) = (arg(e, 2)?, arg(e, 3)? as u32 as i32, arg(e, 4)?, arg(e, 5)?);
            let n = if len < 0 { read_wstr(e, src)?.encode_utf16().count() as u64 + 1 } else { len as u64 };
            if cap == 0 {
                return Ok(n);
            }
            let n = n.min(cap);
            for i in 0..n {
                let c = e.mem.read_n(src + i * 2, 2)?;
                e.mem.write_n(dst + i * 2, 2, c)?;
            }
            Ok(n)
        })),
        // 渡された DLL は、どのフォルダーにあることにしても有る（プラグインが読み込む前に有るかを確かめる）。ほかは無い
        ("KERNEL32.DLL", "GetFileAttributesW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let name = read_wstr(e, arg(e, 1)?)?;
            Ok(if e.extra_dlls.contains_key(&file_key(&name)) { 0x80 } else { 0xffff_ffff })
        })),
        ("KERNEL32.DLL", "GetProcAddress") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // GetProcAddress(handle, name)。ハンドルから DLL 名を引き、関数名があれば入口を作って返す
            let handle = arg(e, 1)?;
            let name_ptr = arg(e, 2)?;
            // 序数での指定（上位が 0）は扱わない
            if name_ptr < 0x1_0000 {
                return Ok(0);
            }
            let name = e.mem.read_cstr(name_ptr, 128)?;
            // 本物として読み込んだ DLL は、その export の番地
            if let Some((_, exports)) = e.modules.values().find(|(base, _)| *base == handle) {
                return Ok(exports.iter().find(|(n, _)| *n == name).map_or(0, |(_, a)| *a));
            }
            let dll = if handle >= 0x7000_0000 { e.loaded.get(((handle - 0x7000_0000) / 0x1_0000) as usize).cloned() } else { Some("KERNEL32.DLL".to_string()) };
            let Some(dll) = dll else { return Ok(0) };
            // 同じ関数には同じ入口を返す
            if let Some(&at) = e.procs.get(&(dll.clone(), name.clone())) {
                return Ok(at);
            }
            let f = resolve(&dll, &name).unwrap_or_else(|| unknown(&dll, &name));
            let at = e.add_thunk_stdcall(f, arg_count(&name));
            e.procs.insert((dll, name), at);
            Ok(at)
        })),
        // ---- C ランタイムの初期化が呼ぶもの（環境、コマンドライン、標準ハンドル、コードページ）。XP の 32 ビット環境を装う ----
        ("KERNEL32.DLL", "GetVersionExA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // OSVERSIONINFOA: [0]=大きさ、[4]=major、[8]=minor、[12]=build、[16]=platform（2=NT）
            let p = arg(e, 1)?;
            e.mem.write_n(p + 4, 4, 5)?;
            e.mem.write_n(p + 8, 4, 1)?;
            e.mem.write_n(p + 12, 4, 2600)?;
            e.mem.write_n(p + 16, 4, 2)?;
            Ok(1)
        })),
        ("KERNEL32.DLL", "GetCommandLineA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let at = e.mem.alloc32(16);
            e.mem.write(at as u64, b"plugin.dll\0")?;
            Ok(at as u64)
        })),
        ("KERNEL32.DLL", "GetEnvironmentStringsW") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(e.mem.alloc32(16) as u64) })),
        ("KERNEL32.DLL", "GetEnvironmentStrings") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(e.mem.alloc32(16) as u64) })),
        ("KERNEL32.DLL", "FreeEnvironmentStringsA" | "FreeEnvironmentStringsW") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(1) })),
        ("KERNEL32.DLL", "GetEnvironmentVariableA") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        ("KERNEL32.DLL", "GetStartupInfoA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // STARTUPINFOA（68 バイト）を 0 で埋め、cb だけ書く
            let p = arg(e, 1)?;
            e.mem.write(p, &[0u8; 68])?;
            e.mem.write_n(p, 4, 68)?;
            Ok(0)
        })),
        ("KERNEL32.DLL", "GetStdHandle") => Some(Box::new(|e: &mut Emu| -> R<u64> { Ok(0x100 + (arg(e, 1)? & 0xf)) })),
        ("KERNEL32.DLL", "GetFileType") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(2) })),
        ("KERNEL32.DLL", "SetHandleCount") => Some(Box::new(|e: &mut Emu| -> R<u64> { arg(e, 1) })),
        ("KERNEL32.DLL", "GetACP" | "GetOEMCP") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(1252) })),
        ("KERNEL32.DLL", "GetModuleFileNameA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // GetModuleFileNameA(module, buf, size)
            let buf = arg(e, 2)?;
            let name = b"C:\\plugin.dll\0";
            e.mem.write(buf, name)?;
            Ok(name.len() as u64 - 1)
        })),
        ("KERNEL32.DLL", "GetCurrentThreadId") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(1) })),
        ("KERNEL32.DLL", "GetCurrentProcess") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0xffff_ffff) })),
        ("KERNEL32.DLL", "GetCPInfo") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // CPINFO: [0]=MaxCharSize（1）、DefaultChar[2]、LeadByte[12]
            let p = arg(e, 2)?;
            e.mem.write(p, &[0u8; 20])?;
            e.mem.write_n(p, 4, 1)?;
            Ok(1)
        })),
        ("KERNEL32.DLL", "GetLastError") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        ("KERNEL32.DLL", "SetLastError") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        ("KERNEL32.DLL", "InterlockedIncrement") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let v = (e.mem.read_n(p, 4)? as u32).wrapping_add(1);
            e.mem.write_n(p, 4, v as u64)?;
            Ok(v as u64)
        })),
        ("KERNEL32.DLL", "InterlockedDecrement") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let v = (e.mem.read_n(p, 4)? as u32).wrapping_sub(1);
            e.mem.write_n(p, 4, v as u64)?;
            Ok(v as u64)
        })),
        ("KERNEL32.DLL", "IsBadReadPtr" | "IsBadWritePtr" | "IsBadCodePtr") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        // 文字の変換。ランタイムの初期化で呼ばれる程度なので、1 バイト文字（ASCII）として写すだけ
        ("KERNEL32.DLL", "MultiByteToWideChar") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // (cp, flags, src, srclen, dst, dstlen)。srclen が -1 なら 0 終端まで（0 を含む）
            let (src, srclen, dst, dstlen) = (arg(e, 3)?, arg(e, 4)? as i32, arg(e, 5)?, arg(e, 6)? as u32 as usize);
            let n = if srclen < 0 { e.mem.read_cstr(src, 4096)?.len() + 1 } else { srclen as usize };
            if dstlen == 0 || dst == 0 {
                return Ok(n as u64);
            }
            for i in 0..n.min(dstlen) {
                let c = e.mem.read_n(src + i as u64, 1)?;
                e.mem.write_n(dst + i as u64 * 2, 2, c)?;
            }
            Ok(n.min(dstlen) as u64)
        })),
        ("KERNEL32.DLL", "WideCharToMultiByte") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // (cp, flags, src, srclen, dst, dstlen, defchar, usedefchar)
            let (src, srclen, dst, dstlen) = (arg(e, 3)?, arg(e, 4)? as i32, arg(e, 5)?, arg(e, 6)? as u32 as usize);
            let mut n = 0usize;
            if srclen < 0 {
                while e.mem.read_n(src + n as u64 * 2, 2)? != 0 {
                    n += 1;
                }
                n += 1;
            } else {
                n = srclen as usize;
            }
            if dstlen == 0 || dst == 0 {
                return Ok(n as u64);
            }
            for i in 0..n.min(dstlen) {
                let c = e.mem.read_n(src + i as u64 * 2, 2)?;
                e.mem.write_n(dst + i as u64, 1, if c < 0x80 { c } else { 0x3f })?;
            }
            Ok(n.min(dstlen) as u64)
        })),
        // 文字の種類（CT_CTYPE1）。ASCII の範囲だけ埋める。A は (locale, type, src, count, out)、W は (type, src, count, out) でワイド文字
        ("KERNEL32.DLL", "GetStringTypeA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (src, count, out) = (arg(e, 3)?, arg(e, 4)? as i32, arg(e, 5)?);
            let n = if count < 0 { e.mem.read_cstr(src, 4096)?.len() + 1 } else { count as usize };
            for i in 0..n {
                let c = e.mem.read_n(src + i as u64, 1)? as u8;
                e.mem.write_n(out + i as u64 * 2, 2, ctype1(c))?;
            }
            Ok(1)
        })),
        ("KERNEL32.DLL", "GetStringTypeW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let (src, count, out) = (arg(e, 2)?, arg(e, 3)? as i32, arg(e, 4)?);
            let n = if count < 0 {
                let mut k = 0u64;
                while e.mem.read_n(src + k * 2, 2)? != 0 {
                    k += 1;
                }
                k as usize + 1
            } else {
                count as usize
            };
            for i in 0..n {
                let c = e.mem.read_n(src + i as u64 * 2, 2)?;
                e.mem.write_n(out + i as u64 * 2, 2, if c < 0x80 { ctype1(c as u8) } else { 0 })?;
            }
            Ok(1)
        })),
        ("KERNEL32.DLL", "LCMapStringA") => Some(Box::new(|e: &mut Emu| -> R<u64> { lc_map(e, 1) })),
        // LCMapStringEx(ロケール名, flags, src, srclen, dst, dstlen, …) は、src から後ろが LCMapStringW と同じ位置
        ("KERNEL32.DLL", "LCMapStringW" | "LCMapStringEx") => Some(Box::new(|e: &mut Emu| -> R<u64> { lc_map(e, 2) })),
        // CPU の機能（SSE2 など）は全部「無い」と答え、最小の命令だけで動くようにする
        ("KERNEL32.DLL", "IsProcessorFeaturePresent") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        ("KERNEL32.DLL", "GetModuleHandleA") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let name = if p == 0 { String::new() } else { e.mem.read_cstr(p, 260)? };
            Ok(module_handle(e, p, &name))
        })),
        ("KERNEL32.DLL", "GetModuleHandleW") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            let p = arg(e, 1)?;
            let name = if p == 0 { String::new() } else { read_wstr(e, p)? };
            Ok(module_handle(e, p, &name))
        })),
        ("KERNEL32.DLL", "GetTickCount") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        ("KERNEL32.DLL", "Sleep") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        // ヒープ。C のランタイムは、ヒープを作れないとその後のメモリ確保が全部失敗する（リバーブのバッファなどが空になる）
        ("KERNEL32.DLL", "HeapCreate") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0x7100_0000) })),
        ("KERNEL32.DLL", "GetProcessHeap") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0x7100_0000) })),
        ("KERNEL32.DLL", "HeapDestroy") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(1) })),
        // Windows XP（5.1）を名乗る。下位 16 ビットが版（上位バイトが minor、下位バイトが major）、上位 16 ビットがビルド番号
        ("KERNEL32.DLL", "GetVersion") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0x0A28_0105) })),
        ("KERNEL32.DLL", "HeapAlloc") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // HeapAlloc(hHeap, flags, size)。返された同じ大きさの領域があれば使い回す（HEAP_ZERO_MEMORY=8 なら 0 で埋める）
            let size = arg(e, 3)? as u32 as usize;
            let at = e.heap_alloc(size, arg(e, 2)? & 8 != 0)?;
            if std::env::var("VSTBRIDGE_HEAP").is_ok() {
                eprintln!("[heap] HeapAlloc {size} バイト → {at:#x}");
            }
            Ok(at as u64)
        })),
        ("KERNEL32.DLL", "HeapReAlloc") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // HeapReAlloc(hHeap, flags, ptr, size)。新しく確保して、古い中身を写す
            let old = arg(e, 3)?;
            let size = arg(e, 4)? as u32 as usize;
            let n = e.heap_sizes.get(&old).copied().unwrap_or(0).min(size);
            let at = e.heap_alloc(size, arg(e, 2)? & 8 != 0)?;
            if n > 0 {
                let mut buf = vec![0u8; n];
                e.mem.read(old, &mut buf)?;
                e.mem.write(at, &buf)?;
            }
            e.heap_free(old);
            Ok(at)
        })),
        ("KERNEL32.DLL", "HeapFree") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // HeapFree(hHeap, flags, ptr)。確保していないポインター、二重の解放を報告する（本物の Windows はヒープの破壊として終了する。調査用 VSTBRIDGE_HEAP=1）
            let ptr = arg(e, 3)?;
            if ptr != 0 {
                let known = e.heap_free(ptr);
                if !known && std::env::var("VSTBRIDGE_HEAP").is_ok() {
                    eprintln!("[heap] HeapFree: 確保していない、または解放済みのポインター {ptr:#x}");
                }
            }
            Ok(1)
        })),
        ("KERNEL32.DLL", "VirtualAlloc") => Some(Box::new(|e: &mut Emu| -> R<u64> {
            // VirtualAlloc(addr, size, ...)。番地の指定があれば（予約した領域の中を使う分だけ確保するなど）その番地を返す。
            // 確保済みでなければ、その番地に領域を置く。指定が無ければ新しく確保する（予約も確保も区別しない）
            let (addr, size) = (arg(e, 1)?, arg(e, 2)?);
            // 番地の指定がありえない範囲（あふれる、ユーザーの番地の外）なら、指定が無いものとして扱う
            if addr != 0 && addr.checked_add(size).is_some_and(|end| end < 0x7fff_0000_0000) {
                let page = addr & !0xfff;
                let end = (addr + size.max(1) + 0xfff) & !0xfff;
                // 1 ページずつ確かめ、無いページの続きをまとめて置く
                let mut p = page;
                while p < end {
                    if e.mem.read_n(p, 1).is_err() {
                        let mut q = p;
                        while q < end && e.mem.read_n(q, 1).is_err() {
                            q += 0x1000;
                        }
                        e.mem.map(p, (q - p) as usize);
                        p = q;
                    } else {
                        p += 0x1000;
                    }
                }
                if std::env::var("VSTBRIDGE_HEAP").is_ok() { eprintln!("[heap] VirtualAlloc {addr:#x} {size:#x} → {page:#x}"); }
                return Ok(page);
            }
            // 本物の Windows と同じく 64 KB の境目にそろえる（Delphi のメモリ管理は、ページ単位の確保と解放の範囲をこの前提で計算する）
            let raw = e.mem.alloc32((size.max(4096) + 0x1_0000) as usize) as u64;
            let at = (raw + 0xffff) & !0xffff;
            if std::env::var("VSTBRIDGE_HEAP").is_ok() { eprintln!("[heap] VirtualAlloc 0 {size:#x} → {at:#x}"); }
            Ok(at)
        })),
        ("KERNEL32.DLL", "InitializeCriticalSection" | "EnterCriticalSection" | "LeaveCriticalSection" | "DeleteCriticalSection") => Some(Box::new(|_e: &mut Emu| -> R<u64> { Ok(0) })),
        // 画面（エディター）の API は gui_api.rs（MSIMG32 の TransparentBlt、AlphaBlend も）
        ("USER32.DLL" | "GDI32.DLL" | "MSIMG32.DLL", name) => crate::fonts::resolve(name).or_else(|| crate::gui_api_w::resolve(name)).or_else(|| crate::gui_api::resolve(name)).or_else(|| crate::win_stubs::resolve(&dll, name)),
        (dll, name) => crate::win_stubs::resolve(dll, name),
    }
}

/// 用意していない import（画面を描く GDI32、USER32 など）は、何もせず無害な値を返すだけにする。
/// 本物の挙動とは違うので、画面を描く結果やファイルの読み書きは当てにできない（音の処理だけを試すための割り切り）
thread_local! {
    /// 次に作る Emu に渡す DLL（ファイル名の大文字 → 中身）。add_extra_dll で足す
    static EXTRA: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<Vec<u8>>>> = Default::default();
}

/// プラグインが LoadLibrary で読む DLL を渡す（MeldaProduction の本体の DLL など）。このあと作るプラグインから使う
pub fn add_extra_dll(file_name: &str, data: Vec<u8>) {
    EXTRA.with(|m| m.borrow_mut().insert(file_key(file_name), std::rc::Rc::new(data)));
}

pub(crate) fn extra_dlls() -> std::collections::HashMap<String, std::rc::Rc<Vec<u8>>> {
    EXTRA.with(|m| m.borrow().clone())
}

/// パスからファイル名だけを大文字で取り出す
fn file_key(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_uppercase()
}

/// 本物として読み込む 2 つ目以降の DLL の置き場（プラグインは 0x10000000、ヒープは 0x60000000 から）
const EXTRA_BASE: u64 = 0x2000_0000;

/// 渡された DLL なら読み込み（1 回だけ）、置いた番地を返す。置く、import をつなぐ、TLS のコールバックと DllMain を呼ぶ。64 ビットだけ
fn load_extra(e: &mut Emu, name: &str) -> R<Option<u64>> {
    let key = file_key(name);
    if let Some((base, _)) = e.modules.get(&key) {
        return Ok(Some(*base));
    }
    let Some(data) = e.extra_dlls.get(&key).cloned() else { return Ok(None) };
    if e.bits != 64 {
        return Ok(None);
    }
    let at = e.modules.values().map(|(b, _)| *b).max().map_or(EXTRA_BASE, |b| (b + 0x1000_0000) & !0xfff_ffff);
    let img = crate::pe::load_at(&mut e.mem, &data, Some(at))?;
    e.modules.insert(key, (img.base, img.exports.clone()));
    crate::pe::patch_imports(e, &data, img.base, resolve, unknown)?;
    for cb in crate::pe::setup_tls(e, &data, img.base)? {
        e.call(cb, &[crate::emu::Arg::Int(img.base), crate::emu::Arg::Int(1), crate::emu::Arg::Int(0)])?;
    }
    if img.entry != img.base {
        e.call(img.entry, &[crate::emu::Arg::Int(img.base), crate::emu::Arg::Int(1), crate::emu::Arg::Int(0)])?;
    }
    Ok(Some(img.base))
}

pub fn unknown(dll: &str, name: &str) -> HostFn {
    eprintln!("[host_stubs] 未対応の import: {dll} ! {name}（0 を返す）");
    let label = format!("{dll} ! {name}");
    Box::new(move |_e: &mut Emu| -> R<u64> {
        // 実際に呼ばれたときだけ出す（VSTBRIDGE_CALLS=1）。何が足りないかを調べるため
        if std::env::var("VSTBRIDGE_CALLS").is_ok() {
            eprintln!("[call] {label}");
        }
        Ok(0)
    })
}

/** ASCII 1 文字の CT_CTYPE1 の種類（C1_UPPER=1、C1_LOWER=2、C1_DIGIT=4、C1_SPACE=8、C1_PUNCT=0x10、C1_CNTRL=0x20、C1_BLANK=0x40、C1_XDIGIT=0x80、C1_ALPHA=0x100） */
fn ctype1(c: u8) -> u64 {
    let ch = c as char;
    (ch.is_ascii_uppercase() as u64)
        | (ch.is_ascii_lowercase() as u64) << 1
        | (ch.is_ascii_digit() as u64) << 2
        | (ch.is_ascii_whitespace() as u64) << 3
        | (ch.is_ascii_punctuation() as u64) << 4
        | (ch.is_ascii_control() as u64) << 5
        | ((c == b' ' || c == 9) as u64) << 6
        | (ch.is_ascii_hexdigit() as u64) << 7
        | (ch.is_ascii_alphabetic() as u64) << 8
}

/// LCMapString(locale, flags, src, srclen, dst, dstlen)。変換はせず写すだけ（dstlen が 0 なら必要な長さ）。unit は 1 文字のバイト数（A は 1、W は 2）
fn lc_map(e: &mut Emu, unit: usize) -> R<u64> {
    let (src, srclen, dst, dstlen) = (arg(e, 3)?, arg(e, 4)? as i32, arg(e, 5)?, arg(e, 6)? as u32 as usize);
    if src == 0 {
        return Ok(0);
    }
    let n = if srclen >= 0 {
        srclen as usize
    } else {
        // 0 で終わるまで（終わりの 0 も含める）
        let mut k = 0;
        while e.mem.read_n(src + (k * unit) as u64, unit)? != 0 {
            k += 1;
        }
        k + 1
    };
    if dstlen == 0 || dst == 0 {
        return Ok(n as u64);
    }
    let m = n.min(dstlen);
    let mut buf = vec![0u8; m * unit];
    e.mem.read(src, &mut buf)?;
    e.mem.write(dst, &buf)?;
    Ok(m as u64)
}

/// ワイド文字の文字列（0 で終わる）を読む
pub(crate) fn read_wstr(e: &Emu, p: u64) -> R<String> {
    let mut out = Vec::new();
    for k in 0..520u64 {
        let c = e.mem.read_n(p + k * 2, 2)? as u16;
        if c == 0 {
            break;
        }
        out.push(c);
    }
    Ok(String::from_utf16_lossy(&out))
}

/// 名前を覚えて、偽のモジュールのハンドルを返す（GetProcAddress で名前に戻す）
fn fake_module(e: &mut Emu, name: &str) -> u64 {
    let name = name.to_ascii_uppercase();
    // 拡張子が DLL でないもの（Delphi の言語別のリソースの .ENU など）は無いことにする
    let file = name.rsplit(['\\', '/']).next().unwrap_or(&name);
    if let Some((_, ext)) = file.rsplit_once('.') {
        if !["DLL", "DRV", "OCX", "CPL", "SYS", "EXE"].contains(&ext) {
            return 0;
        }
    }
    // 32 ビットの KERNEL32 は、export の表を持つ偽の KERNEL32（pe32::fake_kernel32。0x50000000）を返す
    let base_name = file.trim_end_matches(".DLL");
    if e.bits == 32 && base_name == "KERNEL32" && e.mem.read_n(crate::emu::THUNK_BASE, 2).is_ok_and(|v| v == 0x5a4d) {
        return crate::emu::THUNK_BASE;
    }
    let idx = match e.loaded.iter().position(|n| *n == name) {
        Some(i) => i,
        None => {
            e.loaded.push(name.clone());
            e.loaded.len() - 1
        }
    };
    let handle = 0x7000_0000 + idx as u64 * 0x1_0000;
    // ハンドルの番地に、DLL の見出しと export の表を置く（DLL の見出しや関数の一覧を自分で読みに来るものがあるため）。32 ビットだけ
    if e.bits == 32 && e.mem.read_n(handle, 2).is_err() {
        e.mem.map(handle, crate::pe32::FAKE_IMAGE_SIZE as usize);
        let dll = e.loaded[idx].clone();
        let _ = crate::pe32::fake_image(e, handle, &dll, &mut |d, n| resolve(d, n).unwrap_or_else(|| unknown(d, n)));
    }
    handle
}

/// GetModuleHandle。自分（NULL）なら DLL の番地。Windows の基本の DLL（KERNEL32 など）は偽のハンドル、そのほか（mscoree など）は無いことにする
fn module_handle(e: &mut Emu, p: u64, name: &str) -> u64 {
    if p == 0 {
        return if e.image_base == 0 { 0x1000_0000 } else { e.image_base };
    }
    let up = name.to_ascii_uppercase();
    // mscoree（.NET）だけは無いことにする（あると .NET の初期化の道に入る）
    if !up.contains("MSCOREE") { fake_module(e, &up) } else if e.image_base == 0 { 0x1000_0000 } else { 0 }
}
