/*
 * A test program for Verdigris, not part of CorrodeOS: an ordinary Windows
 * program with a window, compiled the normal way by mingw-w64's gcc with
 * -mwindows (the GUI subsystem). It registers a class, makes a window,
 * paints it with GDI (a background, rectangles, an ellipse, lines, text),
 * and runs a message loop that answers the keys, the mouse, a timer and
 * the close button. What it does is printed, a line each, so the boot test
 * can read it; what it draws is for the eye (the boot test takes a
 * screenshot).
 */
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "check.h"

static int paints, clicks, moves, ticks, keys, wheel, sizes;
static int client_w, client_h;
static char typed[64];
static POINT last_click = { -1, -1 };

static void paint(HWND hwnd)
{
    PAINTSTRUCT ps;
    HDC dc = BeginPaint(hwnd, &ps);
    RECT r;
    GetClientRect(hwnd, &r);
    paints++;

    HBRUSH back = CreateSolidBrush(RGB(244, 244, 248));
    FillRect(dc, &r, back);
    DeleteObject(back);

    /* Three coloured rectangles: red, green, blue. */
    HBRUSH red = CreateSolidBrush(RGB(220, 50, 47));
    HBRUSH green = CreateSolidBrush(RGB(60, 170, 80));
    HBRUSH blue = CreateSolidBrush(RGB(38, 110, 220));
    RECT a = { 20, 20, 100, 80 }, b = { 110, 20, 190, 80 }, c = { 200, 20, 280, 80 };
    FillRect(dc, &a, red);
    FillRect(dc, &b, green);
    FillRect(dc, &c, blue);
    DeleteObject(red);
    DeleteObject(green);
    DeleteObject(blue);

    /* An outlined ellipse and a rounded rectangle with a thick pen. */
    HPEN pen = CreatePen(PS_SOLID, 3, RGB(40, 40, 40));
    HPEN old_pen = SelectObject(dc, pen);
    HBRUSH yellow = CreateSolidBrush(RGB(250, 210, 60));
    HBRUSH old_brush = SelectObject(dc, yellow);
    Ellipse(dc, 20, 100, 120, 170);
    RoundRect(dc, 140, 100, 280, 170, 20, 20);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(yellow);
    DeleteObject(pen);

    /* A line, and a dot where the last click was. */
    MoveToEx(dc, 20, 190, NULL);
    LineTo(dc, 280, 230);
    if (last_click.x >= 0) {
        HBRUSH dot = CreateSolidBrush(RGB(200, 0, 120));
        RECT d = { last_click.x - 4, last_click.y - 4, last_click.x + 5, last_click.y + 5 };
        FillRect(dc, &d, dot);
        DeleteObject(dot);
    }

    /* Text: two sizes, then what was typed. */
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, RGB(20, 20, 20));
    TextOutW(dc, 20, 240, L"Hello from a Windows program", 28);
    HFONT big = CreateFontW(-22, 0, 0, 0, FW_BOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, L"Arial");
    HFONT old_font = SelectObject(dc, big);
    SetTextColor(dc, RGB(38, 110, 220));
    TextOutW(dc, 300, 20, L"Verdigris", 9);
    SelectObject(dc, old_font);
    DeleteObject(big);
    char line[128];
    snprintf(line, sizeof line, "clicks %d  keys %d  typed [%s]", clicks, keys, typed);
    SetTextColor(dc, RGB(20, 20, 20));
    TextOutA(dc, 20, 262, line, (int)strlen(line));

    EndPaint(hwnd, &ps);
}

static LRESULT CALLBACK proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    switch (msg) {
    case WM_CREATE:
        printf("window.exe: WM_CREATE\n");
        SetTimer(hwnd, 1, 250, NULL);
        return 0;
    case WM_SIZE:
        sizes++;
        client_w = LOWORD(lp);
        client_h = HIWORD(lp);
        printf("window.exe: WM_SIZE %d x %d\n", client_w, client_h);
        return 0;
    case WM_PAINT:
        paint(hwnd);
        if (paints <= 2)
            printf("window.exe: WM_PAINT %d\n", paints);
        return 0;
    case WM_LBUTTONDOWN:
        clicks++;
        last_click.x = (short)LOWORD(lp);
        last_click.y = (short)HIWORD(lp);
        printf("window.exe: click %d at %d,%d\n", clicks, (int)last_click.x, (int)last_click.y);
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;
    case WM_MOUSEMOVE:
        if (moves++ == 0)
            printf("window.exe: pointer at %d,%d\n", (short)LOWORD(lp), (short)HIWORD(lp));
        return 0;
    case WM_MOUSEWHEEL:
        wheel += (short)HIWORD(wp);
        printf("window.exe: wheel %d\n", wheel);
        return 0;
    case WM_KEYDOWN:
        keys++;
        printf("window.exe: key down vk 0x%02x\n", (unsigned)wp);
        return 0;
    case WM_CHAR:
        printf("window.exe: char '%c'\n", (int)wp);
        if (wp >= 32 && wp < 127 && strlen(typed) < sizeof typed - 1) {
            size_t n = strlen(typed);
            typed[n] = (char)wp;
            typed[n + 1] = 0;
        }
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;
    case WM_TIMER:
        ticks++;
        if (ticks <= 3)
            printf("window.exe: tick %d\n", ticks);
        return 0;
    case WM_CLOSE:
        printf("window.exe: WM_CLOSE\n");
        DestroyWindow(hwnd);
        return 0;
    case WM_DESTROY:
        printf("window.exe: WM_DESTROY after %d paints, %d clicks, %d ticks\n", paints, clicks, ticks);
        KillTimer(hwnd, 1);
        PostQuitMessage(7);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

int WINAPI WinMain(HINSTANCE inst, HINSTANCE prev, LPSTR cmd, int show)
{
    (void)prev;
    (void)cmd;
    (void)show;
    WNDCLASSEXW wc;
    memset(&wc, 0, sizeof wc);
    wc.cbSize = sizeof wc;
    wc.style = CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS;
    wc.lpfnWndProc = proc;
    wc.hInstance = inst;
    wc.hCursor = LoadCursor(NULL, IDC_ARROW);
    wc.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
    wc.lpszClassName = L"VerdigrisTest";
    CHECK("a class registers", RegisterClassExW(&wc) != 0);
    CHECK("the same class twice is refused", RegisterClassExW(&wc) == 0 && GetLastError() == ERROR_CLASS_ALREADY_EXISTS);

    HWND hwnd = CreateWindowExW(0, L"VerdigrisTest", L"Verdigris test", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                                CW_USEDEFAULT, CW_USEDEFAULT, 420, 320, NULL, NULL, inst, NULL);
    CHECK("a window is made", hwnd != NULL);
    CHECK("a class that does not exist is refused", CreateWindowExW(0, L"NoSuchClass", L"x", WS_OVERLAPPEDWINDOW, 0, 0, 10, 10, NULL, NULL, inst, NULL) == NULL);
    if (!hwnd) {
        DONE("window");
    }
    RECT r;
    GetClientRect(hwnd, &r);
    CHECK("its client area is what was asked", r.right == 420 && r.bottom == 320);
    CHECK("it is visible", IsWindowVisible(hwnd));
    CHECK("it has a first WM_PAINT waiting or done", paints > 0 || UpdateWindow(hwnd));

    HDC dc = GetDC(hwnd);
    SetPixel(dc, 5, 5, RGB(1, 2, 3));
    CHECK("a pixel drawn is a pixel read", GetPixel(dc, 5, 5) == RGB(1, 2, 3));
    HDC mem = CreateCompatibleDC(dc);
    HBITMAP bmp = CreateCompatibleBitmap(dc, 16, 16);
    HGDIOBJ old = SelectObject(mem, bmp);
    HBRUSH brush = CreateSolidBrush(RGB(9, 99, 199));
    RECT whole = { 0, 0, 16, 16 };
    FillRect(mem, &whole, brush);
    BitBlt(dc, 300, 270, 16, 16, mem, 0, 0, SRCCOPY);
    CHECK("a bitmap is copied to the window", GetPixel(dc, 305, 275) == RGB(9, 99, 199));
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteObject(brush);
    DeleteDC(mem);
    SIZE size;
    GetTextExtentPoint32W(dc, L"Verdigris", 9, &size);
    CHECK("text has a size", size.cx > 20 && size.cy > 5);
    ReleaseDC(hwnd, dc);
    printf("window.exe: setup %d of %d checks passed\n", checks_run - checks_failed, checks_run);

    MSG msg;
    int code;
    while ((code = GetMessageW(&msg, NULL, 0, 0)) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    printf("window.exe: the loop ended with %d, WM_QUIT code %d\n", code, (int)msg.wParam);
    return (int)msg.wParam;
}
