// Isolated stock Win32 ListView provider diagnostic; no Exact or Wawona data.
#define UNICODE
#define _UNICODE
#define NOMINMAX
#include <windows.h>
#include <commctrl.h>
#include <uxtheme.h>
#include <uiautomation.h>
#include <wrl/client.h>
#include <iostream>
#include <string>
#include <cwchar>
#pragma comment(lib, "comctl32.lib")
#pragma comment(lib, "uxtheme.lib")
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "oleaut32.lib")
#pragma comment(linker, "/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\"")
using Microsoft::WRL::ComPtr;
static HWND list;
static DWORD mode;
static LRESULT CALLBACK wndproc(HWND h,UINT m,WPARAM w,LPARAM l) {
    if (m==WM_CREATE) {
        list=CreateWindowExW(0,WC_LISTVIEWW,L"Machine navigation",
            WS_CHILD|WS_VISIBLE|WS_BORDER|WS_TABSTOP|LVS_SINGLESEL|LVS_SHOWSELALWAYS|LVS_SHAREIMAGELISTS|mode,
            12,12,280,260,h,nullptr,GetModuleHandleW(nullptr),nullptr);
        if(!list) return -1;
        SetWindowTheme(list,L"Explorer",nullptr);
        ListView_SetExtendedListViewStyle(list,LVS_EX_FULLROWSELECT|LVS_EX_DOUBLEBUFFER|LVS_EX_LABELTIP);
        if((mode&LVS_TYPEMASK)==LVS_REPORT) {
            LVCOLUMNW col{}; col.mask=LVCF_TEXT|LVCF_WIDTH; col.pszText=const_cast<wchar_t*>(L"Machines");col.cx=258;
            if(ListView_InsertColumn(list,0,&col)<0) return -1;
        } else {
            ListView_SetColumnWidth(list,0,258);
        }
        const wchar_t* names[]={L"Local workspace",L"Remote workspace"};
        for(int i=0;i<2;i++) {
            LVITEMW item{};item.mask=LVIF_TEXT;item.iItem=i;item.pszText=const_cast<wchar_t*>(names[i]);
            if(ListView_InsertItem(list,&item)<0) return -1;
        }
        ListView_SetItemState(list,0,LVIS_SELECTED|LVIS_FOCUSED,LVIS_SELECTED|LVIS_FOCUSED);
        return 0;
    }
    if(m==WM_SETFOCUS && list) {SetFocus(list);return 0;}
    if(m==WM_DESTROY) {PostQuitMessage(0);return 0;}
    return DefWindowProcW(h,m,w,l);
}
static int serve(const std::wstring& type) {
    mode=type==L"report-no-header" ? LVS_REPORT|LVS_NOCOLUMNHEADER : type==L"report-header" ? LVS_REPORT : LVS_LIST;
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    INITCOMMONCONTROLSEX init{sizeof(init),ICC_LISTVIEW_CLASSES};
    if(!InitCommonControlsEx(&init)) return 2;
    WNDCLASSW cls{};cls.hInstance=GetModuleHandleW(nullptr);cls.lpfnWndProc=wndproc;cls.lpszClassName=L"StockListUiaProbe";
    cls.hCursor=LoadCursorW(nullptr,IDC_ARROW);cls.hbrBackground=GetSysColorBrush(COLOR_WINDOW);
    if(!RegisterClassW(&cls)) return 3;
    HWND h=CreateWindowExW(0,cls.lpszClassName,L"Stock native ListView UIA probe",WS_OVERLAPPEDWINDOW,
        0,0,330,340,nullptr,nullptr,cls.hInstance,nullptr);
    if(!h) return 4;
    ShowWindow(h,SW_SHOW);UpdateWindow(h);SetFocus(list);
    MSG msg{}; while(GetMessageW(&msg,nullptr,0,0)>0) {TranslateMessage(&msg);DispatchMessageW(&msg);}
    return static_cast<int>(msg.wParam);
}
static std::wstring take(BSTR s) {std::wstring value=s?s:L"";SysFreeString(s);return value;}
static std::wstring name(IUIAutomationElement* e) {BSTR s=nullptr;e->get_CurrentName(&s);return take(s);}
static std::wstring cls(IUIAutomationElement* e) {BSTR s=nullptr;e->get_CurrentClassName(&s);return take(s);}
static void selected_rows(IUIAutomationElementArray* items, const wchar_t* prefix) {
    if(!items){std::wcout<<prefix<<L" none\n";return;}
    int n=0;items->get_Length(&n); std::wcout<<prefix<<L" count="<<n;
    for(int i=0;i<n && i<16;i++){ComPtr<IUIAutomationElement> e;if(SUCCEEDED(items->GetElement(i,&e)))std::wcout<<L" ["<<name(e.Get())<<L"]";}
    std::wcout<<L"\n";
}
static int inspect(HWND h, const wchar_t* label=nullptr, const wchar_t* expected=nullptr, int expected_count=-1) {
    const bool strict=label!=nullptr;
    bool name_ok=false, selection_ok=false, items_ok=false;
    int selected_item_count=0, selection_item_count=0;
    bool selected_item_names=true;
    if(!IsWindow(h)) return 5;
    HRESULT hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    if(FAILED(hr)) return 6;
    int result=0;
    {
    ComPtr<IUIAutomation> uia;
    hr=CoCreateInstance(__uuidof(CUIAutomation),nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&uia));
    ComPtr<IUIAutomationElement> root;
    if(FAILED(hr)||FAILED(uia->ElementFromHandle(h,&root))) result=7;
    else {
        ComPtr<IUIAutomationCondition> all;
        ComPtr<IUIAutomationElementArray> items;
        if(FAILED(uia->CreateTrueCondition(&all))||FAILED(root->FindAll(TreeScope_Subtree,all.Get(),&items))) result=8;
        else {
            int n=0;items->get_Length(&n);std::wcout<<L"native_stock_tree_elements="<<n<<L"\n";
            if(n<1||n>32) result=9;
            const std::wstring expected_name=expected && std::wstring(expected)!=L"none" ? expected : L"";
            const int expected_selected=expected_name.empty()?0:1;
            for(int i=0;i<n && i<32;i++) {
                ComPtr<IUIAutomationElement> e;if(FAILED(items->GetElement(i,&e))) {result=10;break;}
                CONTROLTYPEID type=0;e->get_CurrentControlType(&type);
                std::wcout<<L"node "<<i<<L" class=["<<cls(e.Get())<<L"] name=["<<name(e.Get())<<L"] control_type="<<type<<L"\n";
                if(i==0 && strict)name_ok=cls(e.Get())==L"SysListView32" && type==UIA_ListControlTypeId && name(e.Get())==label;
                ComPtr<IUIAutomationSelectionPattern> selection;
                hr=e->GetCurrentPatternAs(UIA_SelectionPatternId,IID_PPV_ARGS(&selection));
                if(SUCCEEDED(hr)&&selection) {
                    BOOL multi=FALSE;selection->get_CurrentCanSelectMultiple(&multi);
                    ComPtr<IUIAutomationElementArray> rows;HRESULT sel=selection->GetCurrentSelection(&rows);
                    std::wcout<<L"  SelectionPattern supported multi="<<multi<<L" hr="<<std::hex<<sel<<std::dec<<L"\n";
                    if(SUCCEEDED(sel)) selected_rows(rows.Get(),L"  standard_selected");
                    if(i==0 && strict && SUCCEEDED(sel) && rows && !multi) {
                        int count=-1;rows->get_Length(&count);
                        selection_ok=count==expected_selected;
                        if(count==1) {
                            ComPtr<IUIAutomationElement> selected;
                            selection_ok=selection_ok && SUCCEEDED(rows->GetElement(0,&selected)) && name(selected.Get())==expected_name;
                        }
                    }
                } else std::wcout<<L"  SelectionPattern unsupported hr="<<std::hex<<hr<<std::dec<<L"\n";
                ComPtr<IUIAutomationSelectionItemPattern> item;
                if(SUCCEEDED(e->GetCurrentPatternAs(UIA_SelectionItemPatternId,IID_PPV_ARGS(&item)))&&item) {
                    BOOL selected=FALSE;HRESULT itemHr=item->get_CurrentIsSelected(&selected);std::wcout<<L"  SelectionItem selected="<<selected<<L"\n";
                    if(strict && SUCCEEDED(itemHr)) {
                        selection_item_count++;
                        if(selected) {selected_item_count++;selected_item_names &= name(e.Get())==expected_name;}
                    }
                }
                ComPtr<IUIAutomationLegacyIAccessiblePattern> legacy;
                if(SUCCEEDED(e->GetCurrentPatternAs(UIA_LegacyIAccessiblePatternId,IID_PPV_ARGS(&legacy)))&&legacy) {
                    ComPtr<IUIAutomationElementArray> rows;HRESULT sel=legacy->GetCurrentSelection(&rows);
                    if(SUCCEEDED(sel)) selected_rows(rows.Get(),L"  legacy_selected");
                }
            }
            if(strict) {
                items_ok=selection_item_count==expected_count && selected_item_count==expected_selected && selected_item_names;
                std::wcout<<L"strict_native_name="<<name_ok<<L" strict_selection_pattern="<<selection_ok<<L" strict_selection_items="<<items_ok<<L"\n";
                if(result==0 && !(name_ok&&selection_ok&&items_ok))result=11;
            }
        }
    }
    }
    CoUninitialize();return result;
}
int wmain(int argc,wchar_t** argv) {
    if(argc==6 && std::wstring(argv[1])==L"--assert") {
        return inspect(reinterpret_cast<HWND>(_wcstoui64(argv[2],nullptr,10)),argv[3],argv[4],_wtoi(argv[5]));
    }
    if(argc!=3)return 1;
    if(std::wstring(argv[1])==L"--serve")return serve(argv[2]);
    if(std::wstring(argv[1])==L"--inspect")return inspect(reinterpret_cast<HWND>(_wcstoui64(argv[2],nullptr,10)));
    return 1;
}
