//! Windows の API（stdcall）の引数の個数。呼ばれた側が引数を片付ける（ret N）ので、個数が違うとスタックがずれて戻り先が壊れる。
//! 値は Microsoft が公開している各関数の仕様どおり。載っていない API は 0 個として扱う（host_stubs.rs の arg_count が、ここを引く）

/// GUI まわり（ole32、USER32、GDI32、SHELL32）。エディターを開かない限りほとんど呼ばれないが、初期化で OleInitialize などが呼ばれる
pub fn gui_arg_count(name: &str) -> Option<u64> {
    Some(match name {
        // ole32
        "OleInitialize" | "RevokeDragDrop" => 1,
        "OleUninitialize" => 0,
        "RegisterDragDrop" => 2,
        "CoCreateInstance" => 5,
        // SHELL32
        "DragQueryFileA" => 4,
        // GDI32
        "CreateBrushIndirect" | "CreateCompatibleDC" | "CreateFontIndirectA" | "CreatePenIndirect" | "CreateSolidBrush" | "DeleteDC" | "DeleteObject" | "GetStockObject" => 1,
        "GetCurrentObject" | "SelectObject" | "SetBkColor" | "SetBkMode" | "SetTextColor" => 2,
        "CreateCompatibleBitmap" | "DPtoLP" | "GetObjectA" | "LineTo" => 3,
        "MoveToEx" => 4,
        "CreateBitmap" => 5,
        "BitBlt" => 9,
        // USER32
        "DestroyWindow" | "DispatchMessageA" | "GetAsyncKeyState" | "GetCursorPos" | "GetDC" | "GetSysColorBrush" | "GetSystemMetrics" | "RegisterClassA" | "SetCursor" | "ShowCursor" | "GetParent" => 1,
        "GetDoubleClickTime" => 0,
        "GetKeyboardType" => 1,
        "BeginPaint" | "EndPaint" | "GetWindowLongA" | "GetWindowRect" | "LoadBitmapA" | "LoadCursorA" | "ReleaseDC" | "SetCursorPos" | "UnregisterClassA" => 2,
        "FillRect" | "GetUpdateRect" | "SetWindowLongA" => 3,
        "DefWindowProcA" | "MapWindowPoints" | "SetTimer" => 4,
        "KillTimer" | "RegisterTouchWindow" => 2,
        "EnumChildWindows" => 3,
        "SetWindowsHookExW" | "SetWindowsHookExA" | "ChangeWindowMessageFilterEx" => 4,
        "UnhookWindowsHookEx" | "GetWindowDpiAwarenessContext" | "SetThreadDpiAwarenessContext" | "GetAwarenessFromDpiAwarenessContext" => 1,
        "GetThreadDpiAwarenessContext" => 0,
        "DrawTextA" | "PeekMessageA" => 5,
        "CreateWindowExA" => 12,
        // MSIMG32
        "TransparentBlt" | "AlphaBlend" => 11,
        _ => return None,
    })
}

/// GDI+ の平らな API（gdiplus.dll）。描かない（0 を返す）が、32 ビットでは引数を片付けないとスタックがずれる
pub fn gdiplus_arg_count(name: &str) -> Option<u64> {
    Some(match name {
        "GdiFlush" => 0,
        "GdipAlloc" | "GdipFree" | "GdiplusShutdown" | "GdipClosePathFigure" | "GdipStartPathFigure" | "GdipCreateImageAttributes" | "GdipCreateMatrix" | "GdipGetGenericFontFamilySansSerif"
        | "GdipDeleteBrush" | "GdipDeleteFont" | "GdipDeleteFontFamily" | "GdipDeleteGraphics" | "GdipDeleteMatrix" | "GdipDeletePath" | "GdipDeletePen" | "GdipDisposeImage" | "GdipDisposeImageAttributes" => 1,
        "GdipBitmapUnlockBits" | "GdipCloneBrush" | "GdipCloneImage" | "GdipClonePath" | "GdipCreateBitmapFromStream" | "GdipCreateBitmapFromStreamICM" | "GdipCreateFromHDC" | "GdipCreateFromHWND"
        | "GdipCreatePath" | "GdipCreatePathGradientFromPath" | "GdipCreateSolidFill" | "GdipGetDpiY" | "GdipGetFamily" | "GdipGetFontSize" | "GdipGetFontStyle" | "GdipGetImageGraphicsContext"
        | "GdipGetImageHeight" | "GdipGetImageWidth" | "GdipGetPathGradientPointCount" | "GdipGetPathLastPoint" | "GdipGetWorldTransform" | "GdipSetInterpolationMode" | "GdipSetPixelOffsetMode"
        | "GdipSetSmoothingMode" | "GdipSetTextRenderingHint" | "GdipSetPageUnit" | "GdipSetPathFillMode" | "GdipSetPathGradientCenterColor" | "GdipSetPathGradientCenterPoint" | "GdipSetPenColor"
        | "GdipSetPenWidth" | "GdipSetPenDashOffset" | "GdipSetPenDashStyle" | "GdipSetPenLineJoin" | "GdipSetSolidFillColor" | "GdipSetWorldTransform" | "GdipTransformPath" => 2,
        "GdiplusStartup" | "GdipCreateBitmapFromResource" | "GdipCreateFontFamilyFromName" | "GdipCreateHBITMAPFromBitmap" | "GdipDrawPath" | "GdipFillPath" | "GdipGetCellAscent" | "GdipGetCellDescent"
        | "GdipGetEmHeight" | "GdipGetLineSpacing" | "GdipGetFontHeightGivenDPI" | "GdipSetPathGradientSurroundColorsWithCount" | "GdipSetPenDashArray" => 3,
        "GdipBitmapGetPixel" | "GdipCreatePen1" | "GdipDrawPolygon" | "GdipGetPathWorldBounds" | "GdipSetLinePresetBlend" | "GdipSetPenLineCap197819" | "GdipTranslateWorldTransform" => 4,
        "GdipAddPathEllipse" | "GdipAddPathLine" | "GdipAddPathRectangle" | "GdipBitmapLockBits" | "GdipCreateFont" | "GdipFillPolygon" | "GdipIsVisiblePathPoint" => 5,
        "GdipCreateBitmapFromScan0" | "GdipCreateLineBrush" | "GdipDrawEllipse" | "GdipDrawLine" | "GdipDrawRectangle" | "GdipFillEllipse" | "GdipFillRectangle" | "GdipSetClipRect"
        | "GdipSetImageAttributesColorMatrix" => 6,
        "GdipAddPathArc" | "GdipCreateMatrix2" | "GdipDrawString" | "GdipSetMatrixElements" => 7,
        "GdipAddPathString" => 8,
        "GdipAddPathBezier" | "GdipMeasureString" => 9,
        "GdipDrawImageRectRectI" => 14,
        _ => return None,
    })
}
