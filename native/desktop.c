#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include "motion.h"

static volatile LONG request,active,fault;
static LONG load_word(volatile LONG *v){return InterlockedCompareExchange(v,0,0);}
void ob_request(int v){InterlockedExchange(&request,v);}
int ob_active(void){return (int)load_word(&active);}
int ob_fault(void){return (int)InterlockedExchange(&fault,0);}

// All remaining hook state belongs exclusively to the message thread.
static HHOOK hook;
static Filter filter;
static POINT cursor;
static LARGE_INTEGER freq,last;
static int busy,config;
static void anchor(POINT p){
    cursor=p;
    reset(&filter,p.x,p.y);
    QueryPerformanceCounter(&last);
}
static void fail_open(void){
    InterlockedExchange(&active,0);
    InterlockedExchange(&fault,1);
}
static LRESULT CALLBACK on_mouse(int code,WPARAM msg,LPARAM data){
    if(code==HC_ACTION && !busy && config && load_word(&active) &&
       load_word(&request)==config && GetAsyncKeyState(VK_F12)>=0){
        MSLLHOOKSTRUCT *e=(MSLLHOOKSTRUCT*)data;
        POINT p=e->pt;
        if(e->flags&LLMHF_INJECTED){
            translate_history(&filter,p.x-cursor.x,p.y-cursor.y);
            cursor=p;
        }else if(msg!=WM_MOUSEMOVE){
            if(msg==WM_LBUTTONDOWN || msg==WM_RBUTTONDOWN || msg==WM_MBUTTONDOWN)anchor(p);
        }else if(p.x!=cursor.x || p.y!=cursor.y){
            LARGE_INTEGER stamp;
            QueryPerformanceCounter(&stamp);
            double dt=(double)(stamp.QuadPart-last.QuadPart)/freq.QuadPart;
            last=stamp;
            if(dt>.024){
                anchor(p);
                filter.fresh=0;
            }else{
                int x=(int)filter.a[0].raw+p.x-cursor.x;
                int y=(int)filter.a[1].raw+p.y-cursor.y;
                RECT r;
                if(!GetClipCursor(&r)){
                    fail_open();
                }else if(x<r.left || x>=r.right || y<r.top || y>=r.bottom ||
                         p.x<r.left || p.x>=r.right || p.y<r.top || p.y>=r.bottom){
                    anchor(p);
                }else{
                    int t[2],cap=reach_of(config);
                    smooth(&filter,x,y,dt,config,t);
                    int a=constrain_axis(t[0],cursor.x,p.x,x,cap);
                    int b=constrain_axis(t[1],cursor.y,p.y,y,cap);
                    if((a==p.x && b==p.y) || a<r.left || a>=r.right || b<r.top || b>=r.bottom){
                        cursor=p;
                    }else if(load_word(&request)==config && GetAsyncKeyState(VK_F12)>=0){
                        busy=1;
                        BOOL ok=(a==cursor.x && b==cursor.y) || SetCursorPos(a,b);
                        busy=0;
                        if(ok){cursor.x=a;cursor.y=b;return 1;}
                        fail_open();
                    }else anchor(p);
                }
            }
        }
    }
    return CallNextHookEx(NULL,code,msg,data);
}
static void detach(void){
    InterlockedExchange(&active,0);
    config=0;
    if(hook){UnhookWindowsHookEx(hook);hook=NULL;}
}
void ob_run(void){
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    if(!QueryPerformanceFrequency(&freq)){fail_open();return;}
    for(;;){
        MSG msg;
        while(PeekMessageW(&msg,NULL,0,0,PM_REMOVE)){
            if(msg.message==WM_QUIT){detach();return;}
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        int wanted=(int)load_word(&request);
        if(wanted<0)break;
        if(load_word(&fault) || GetAsyncKeyState(VK_F12)<0)wanted=0;
        if(!wanted){
            if(hook)detach();
        }else if(wanted!=config || !load_word(&active)){
            POINT p;
            if(!hook)hook=SetWindowsHookExW(WH_MOUSE_LL,on_mouse,GetModuleHandleW(NULL),0);
            if(!hook || !GetCursorPos(&p)){detach();fail_open();}
            else{anchor(p);config=wanted;InterlockedExchange(&active,wanted);}
        }
        MsgWaitForMultipleObjectsEx(0,NULL,8,QS_ALLINPUT,MWMO_INPUTAVAILABLE);
    }
    detach();
}

// Called only by the miniquad UI thread. Borrow the host HWND and own our HICONs.
static BOOL CALLBACK find_host(HWND w,LPARAM dest){
    WCHAR title[64];
    if(GetWindowTextW(w,title,64) && lstrcmpW(title,L"Oblivion")==0){
        *(HWND*)dest=w;return FALSE;
    }
    return TRUE;
}
static HICON glyph(int n,double t){
    BITMAPINFO bi={0};
    bi.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth=n;bi.bmiHeader.biHeight=-n;
    bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;
    DWORD *bits=NULL;
    HBITMAP color=CreateDIBSection(NULL,&bi,DIB_RGB_COLORS,(void**)&bits,NULL,0);
    BYTE zero[512]={0};
    HBITMAP mask=CreateBitmap(n,n,1,1,zero);
    HICON icon=NULL;
    if(color && mask && bits){
        for(int y=0;y<n;y++)for(int x=0;x<n;x++){
            double u=(x+.5)/n-.5,v=(y+.5)/n-.5;
            int ink=t<.95 && fabs(v)<.052 && fabs(u)<.42*(1-t);
            for(int sign=-1;sign<=1;sign+=2){
                double a=sign*t*.7853981634,b=v-sign*.235*(1-t);
                double dx=u*cos(a)+b*sin(a),dy=b*cos(a)-u*sin(a);
                if(fabs(dx)<.29+.13*t && fabs(dy)<.056)ink=1;
            }
            bits[y*n+x]=ink?0xffb05cff:0xff100d1b;
        }
        ICONINFO ii={TRUE,0,0,mask,color};
        icon=CreateIconIndirect(&ii);
    }
    if(mask)DeleteObject(mask);
    if(color)DeleteObject(color);
    return icon;
}
void ob_icon(int frame){
    static HWND host;
    static HICON owned[2],original[2];
    static int shown=-1;
    if(frame==shown)return;
    if(!host)EnumThreadWindows(GetCurrentThreadId(),find_host,(LPARAM)&host);
    if(!host)return;
    for(int i=0;i<2;i++){
        HICON h=frame<0?original[i]:glyph(i?64:16,frame/12.);
        if(frame>=0 && !h)continue;
        HICON old=(HICON)SendMessageW(host,WM_SETICON,i?ICON_BIG:ICON_SMALL,(LPARAM)h);
        if(!owned[i])original[i]=old;
        if(owned[i])DestroyIcon(owned[i]);
        owned[i]=frame<0?NULL:h;
    }
    shown=frame;
}
int ob_focused(void){
    static HWND host;
    if(!host)EnumThreadWindows(GetCurrentThreadId(),find_host,(LPARAM)&host);
    return host && !IsIconic(host) && GetForegroundWindow()==host;
}