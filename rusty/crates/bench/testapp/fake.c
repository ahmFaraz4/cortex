/* Stand-in for the two editors, only to try rusty-bench itself (also under wine): Home → click → text rows. An answer to
   a key is painted after DELAY ms (environment), so the measured value is known.
   x86_64-w64-mingw32-gcc -mwindows fake.c -o fake.exe -lgdi32 */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
static char line[200]; static int n, open_, off = 450, tab, delay = 40, caret = 1; static HFONT f;
static void paint(HWND h) {
  PAINTSTRUCT p; HDC s = BeginPaint(h, &p); RECT c; GetClientRect(h, &c); HDC d = CreateCompatibleDC(s); HBITMAP b = CreateCompatibleBitmap(s, c.right, c.bottom); SelectObject(d, b); SelectObject(d, f);
  FillRect(d, &c, GetStockObject(BLACK_BRUSH)); SetTextColor(d, 0xe0e0e0); SetBkMode(d, TRANSPARENT);
  if (!open_) TextOutA(d, 300, 190, "BenchProject", 12);
  else for (int i = 0; i < 40; i++) { char t[200]; if (i == 12 && !tab) snprintf(t, 200, "%s", line); else snprintf(t, 200, "%s line %d of the text, some words to look at", tab ? "other" : "big", i + off); TextOutA(d, 310, 100 + i * 22, t, strlen(t));
    if (i == 12 && !tab && caret) { SIZE z; GetTextExtentPoint32A(d, line, n, &z); RECT r = {310 + z.cx, 100 + i * 22, 312 + z.cx, 118 + i * 22}; FillRect(d, &r, GetStockObject(WHITE_BRUSH)); } }
  BitBlt(s, 0, 0, c.right, c.bottom, d, 0, 0, SRCCOPY); DeleteObject(b); DeleteDC(d); EndPaint(h, &p);
}
static void soon(HWND h) { caret = 1; Sleep(delay); InvalidateRect(h, 0, 0); UpdateWindow(h); }
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
  switch (m) {
    case WM_PAINT: paint(h); return 0; case WM_ERASEBKGND: return 1;
    case WM_TIMER: caret = !caret; InvalidateRect(h, 0, 0); return 0;
    case WM_LBUTTONDOWN: if (!open_) { open_ = 1; SetWindowTextA(h, "BenchProject - Fake"); soon(h); } return 0;
    case WM_CHAR: if (w == 8) { if (n) line[--n] = 0; } else if (w >= 32 && n < 190) { line[n++] = (char)w; line[n] = 0; } else return 0; soon(h); return 0;
    case WM_MOUSEWHEEL: off += (short)HIWORD(w) < 0 ? 3 : -3; soon(h); return 0;
    case WM_KEYDOWN: if (GetKeyState(VK_CONTROL) < 0) { if (w == VK_TAB) { tab = !tab; soon(h); } if (w == 'S') { STARTUPINFOA s = {sizeof s}; PROCESS_INFORMATION p; char c[300]; snprintf(c, 300, "%s 3000", getenv("FAKETEX")); CreateProcessA(0, c, 0, 0, 0, 0, 0, 0, &s, &p); } } return 0;
    case WM_DESTROY: PostQuitMessage(0); return 0; }
  return DefWindowProcA(h, m, w, l);
}
int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR a, int s) {
  if (atoi(a) > 0) { Sleep(atoi(a)); return 0; } /* plays pdflatex.exe */
  SetProcessDPIAware(); if (getenv("DELAY")) delay = atoi(getenv("DELAY")); f = CreateFontA(-14, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 4, FIXED_PITCH, "Courier New");
  WNDCLASSA c = {0, proc, 0, 0, i, 0, LoadCursorA(0, (LPCSTR)IDC_ARROW), 0, 0, "fake"}; RegisterClassA(&c); HWND h = CreateWindowA("fake", "Fake", WS_POPUP | WS_VISIBLE, 60, 40, 1600, 900, 0, 0, i, 0); SetTimer(h, 1, 530, 0); SetForegroundWindow(h); MSG m;
  while (GetMessageA(&m, 0, 0, 0)) { TranslateMessage(&m); DispatchMessageA(&m); } return 0;
}
