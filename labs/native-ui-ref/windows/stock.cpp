// Minimal Win32 reference for stock desktop navigation, controls and layout.
#define UNICODE
#define _UNICODE
#define NOMINMAX
#include <windows.h>
#include <commctrl.h>
#include <shellapi.h>
#include <uxtheme.h>
#include <string>
#include <algorithm>
#include <cwctype>

#pragma comment(lib, "comctl32.lib")
#pragma comment(lib, "uxtheme.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(linker, "/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\"")

static HWND searchBox, tree, sidebarTitle, detailTitle, connection, kind, status, start;
static HFONT font, titleFont;
static HIMAGELIST icons;
static bool populating = false;
static std::wstring selected = L"Local workspace";
static const wchar_t* items[] = {L"Local workspace", L"Remote workspace"};
static int scale(HWND w, int v) { return MulDiv(v, (int)GetDpiForWindow(w), 96); }
static HWND child(HWND p, const wchar_t* cls, const wchar_t* text, DWORD style, int id, DWORD ex = 0) {
    return CreateWindowExW(ex, cls, text, WS_CHILD | WS_VISIBLE | style, 0,0,1,1,
        p, reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)), GetModuleHandleW(nullptr), nullptr);
}
static void updateDetail(const wchar_t* name) {
    selected = name;
    SetWindowTextW(detailTitle, selected.c_str());
    SetWindowTextW(kind, selected == items[0] ? L"Native shell" : L"SSH");
    SetWindowTextW(status, L"Stopped");
}
static void setFonts(HWND hwnd) {
    NONCLIENTMETRICSW metrics{sizeof(metrics)};
    if (!SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, sizeof(metrics), &metrics, 0, GetDpiForWindow(hwnd)))
        SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, sizeof(metrics), &metrics, 0);
    if (font) DeleteObject(font);
    if (titleFont) DeleteObject(titleFont);
    font = CreateFontIndirectW(&metrics.lfMessageFont);
    LOGFONTW title = metrics.lfMessageFont;
    title.lfHeight = -scale(hwnd, 24);
    title.lfWeight = FW_SEMIBOLD;
    titleFont = CreateFontIndirectW(&title);
    for (HWND h : {searchBox,tree,sidebarTitle,connection,kind,status,start})
        SendMessageW(h, WM_SETFONT, reinterpret_cast<WPARAM>(font), TRUE);
    SendMessageW(detailTitle, WM_SETFONT, reinterpret_cast<WPARAM>(titleFont), TRUE);
}
static HTREEITEM insert(const wchar_t* value, HTREEITEM parent, LPARAM id, int image) {
    TVINSERTSTRUCTW row{};
    row.hParent = parent;
    row.hInsertAfter = TVI_LAST;
    row.item.mask = TVIF_TEXT | TVIF_PARAM;
    row.item.pszText = const_cast<wchar_t*>(value);
    row.item.lParam = id;
    if (icons && image >= 0) {
        row.item.mask |= TVIF_IMAGE | TVIF_SELECTEDIMAGE;
        row.item.iImage = row.item.iSelectedImage = image;
    }
    return TreeView_InsertItem(tree, &row);
}
static void rebuild() {
    wchar_t buf[256]{};
    GetWindowTextW(searchBox, buf, 256);
    std::wstring term(buf); std::transform(term.begin(), term.end(), term.begin(), [](wchar_t c){return (wchar_t)towlower(c);});
    populating = true;
    TreeView_DeleteAllItems(tree);
    auto group = insert(L"Machines", TVI_ROOT, 0, -1);
    HTREEITEM current = nullptr;
    for (int i=0; i<2; ++i) {
        std::wstring lower(items[i]); std::transform(lower.begin(), lower.end(), lower.begin(), [](wchar_t c){return (wchar_t)towlower(c);});
        if (lower.find(term) == std::wstring::npos) continue;
        auto row = insert(items[i], group, i+1, i);
        if (selected == items[i]) current = row;
    }
    TreeView_Expand(tree, group, TVE_EXPAND);
    if (current) TreeView_SelectItem(tree, current);
    populating = false;
}
static void layout(HWND hwnd) {
    RECT r{}; GetClientRect(hwnd, &r);
    auto s=[&](int v){return scale(hwnd,v);};
    int left=s(240), x=left+s(20), content=std::max(s(160),static_cast<int>(r.right)-x-s(20));
    MoveWindow(sidebarTitle,s(12),s(12),left-s(24),s(24),TRUE);
    MoveWindow(searchBox,s(12),s(44),left-s(24),s(32),TRUE);
    MoveWindow(tree,s(12),s(84),left-s(24),std::max(s(80),static_cast<int>(r.bottom)-s(96)),TRUE);
    MoveWindow(detailTitle,x,s(20),content,s(34),TRUE);
    MoveWindow(connection,x,s(66),content,s(24),TRUE);
    MoveWindow(kind,x,s(102),content,s(24),TRUE);
    MoveWindow(status,x,s(138),content,s(24),TRUE);
    MoveWindow(start,x,s(174),s(120),s(32),TRUE);
    InvalidateRect(hwnd,nullptr,TRUE);
}
static LRESULT CALLBACK wndproc(HWND hwnd, UINT msg, WPARAM w, LPARAM l) {
    switch (msg) {
    case WM_CREATE: {
        sidebarTitle=child(hwnd,L"STATIC",L"Machines",SS_LEFT,1);
        searchBox=child(hwnd,L"EDIT",L"",WS_TABSTOP|ES_AUTOHSCROLL,2,WS_EX_CLIENTEDGE);
        SendMessageW(searchBox,EM_SETCUEBANNER,TRUE,reinterpret_cast<LPARAM>(L"Search machines"));
        tree=child(hwnd,WC_TREEVIEWW,L"",WS_TABSTOP|TVS_HASBUTTONS|TVS_SHOWSELALWAYS|TVS_FULLROWSELECT,3,WS_EX_CLIENTEDGE);
        SetWindowTheme(tree,L"Explorer",nullptr);
        icons=ImageList_Create(scale(hwnd,16),scale(hwnd,16),ILC_COLOR32|ILC_MASK,2,2);
        for (auto id : {SIID_DESKTOPPC,SIID_SERVER}) {
            SHSTOCKICONINFO info{sizeof(info)};
            if (SUCCEEDED(SHGetStockIconInfo(id,SHGSI_ICON|SHGSI_SMALLICON,&info))) {
                ImageList_AddIcon(icons,info.hIcon); DestroyIcon(info.hIcon);
            }
        }
        if (ImageList_GetImageCount(icons)==2) TreeView_SetImageList(tree,icons,TVSIL_NORMAL);
        else { ImageList_Destroy(icons); icons=nullptr; }
        detailTitle=child(hwnd,L"STATIC",items[0],SS_LEFT,4);
        connection=child(hwnd,L"STATIC",L"Connection",SS_LEFT,5);
        kind=child(hwnd,L"STATIC",L"Native shell",SS_LEFT,6);
        status=child(hwnd,L"STATIC",L"Stopped",SS_LEFT,7);
        start=child(hwnd,L"BUTTON",L"Start",WS_TABSTOP|BS_PUSHBUTTON,8);
        for (HWND h : {sidebarTitle,searchBox,tree,detailTitle,connection,kind,status,start}) if (!h) return -1;
        setFonts(hwnd); rebuild(); layout(hwnd);
        return 0;
    }
    case WM_SIZE: if (tree) layout(hwnd); return 0;
    case WM_DPICHANGED: {
        const RECT* r=reinterpret_cast<const RECT*>(l);
        SetWindowPos(hwnd,nullptr,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);
        setFonts(hwnd); layout(hwnd); return 0;
    }
    case WM_NOTIFY: {
        const NMHDR* hdr=reinterpret_cast<const NMHDR*>(l);
        if (hdr->hwndFrom==tree && hdr->code==TVN_SELCHANGEDW && !populating) {
            const auto* event=reinterpret_cast<const NMTREEVIEWW*>(l);
            if (event->itemNew.lParam>=1 && event->itemNew.lParam<=2) updateDetail(items[event->itemNew.lParam-1]);
        }
        return 0;
    }
    case WM_COMMAND:
        if (LOWORD(w)==2 && HIWORD(w)==EN_CHANGE) rebuild();
        if (LOWORD(w)==8 && HIWORD(w)==BN_CLICKED) SetWindowTextW(status,L"Requested");
        return 0;
    case WM_ERASEBKGND: {
        RECT r{}; GetClientRect(hwnd,&r);
        FillRect(reinterpret_cast<HDC>(w),&r,GetSysColorBrush(COLOR_WINDOW));
        r.right=scale(hwnd,240); FillRect(reinterpret_cast<HDC>(w),&r,GetSysColorBrush(COLOR_BTNFACE));
        return 1;
    }
    case WM_CTLCOLORSTATIC: {
        HDC dc=reinterpret_cast<HDC>(w); SetTextColor(dc,GetSysColor(COLOR_WINDOWTEXT));
        SetBkMode(dc,TRANSPARENT);
        return reinterpret_cast<LRESULT>(GetSysColorBrush(reinterpret_cast<HWND>(l)==sidebarTitle?COLOR_BTNFACE:COLOR_WINDOW));
    }
    case WM_DESTROY:
        if (icons) ImageList_Destroy(icons);
        if (font) DeleteObject(font);
        if (titleFont) DeleteObject(titleFont);
        PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(hwnd,msg,w,l);
}
int WINAPI wWinMain(HINSTANCE instance,HINSTANCE,LPWSTR,int show) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    INITCOMMONCONTROLSEX controls{sizeof(controls),ICC_TREEVIEW_CLASSES|ICC_STANDARD_CLASSES};
    if (!InitCommonControlsEx(&controls)) return 1;
    WNDCLASSW cls{}; cls.hInstance=instance; cls.lpfnWndProc=wndproc;
    cls.lpszClassName=L"ExactStockReference"; cls.hCursor=LoadCursorW(nullptr,IDC_ARROW);
    if (!RegisterClassW(&cls)) return 2;
    HWND window=CreateWindowExW(0,cls.lpszClassName,L"Native reference - Windows",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,
        CW_USEDEFAULT,CW_USEDEFAULT,1024,680,nullptr,nullptr,instance,nullptr);
    if (!window) return 3;
    ShowWindow(window,show); UpdateWindow(window);
    MSG msg{};
    while (GetMessageW(&msg,nullptr,0,0)>0) {
        if (!IsDialogMessageW(window,&msg)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    return (int)msg.wParam;
}
