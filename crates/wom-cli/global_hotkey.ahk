#Requires AutoHotkey v2.0
#SingleInstance Force

; Alt+Space - 聚焦 wom-cli.exe 的窗口：
;   1. 目标进程自身的可见窗口
;   2. 附加到目标进程的控制台取 GetConsoleWindow ，再用 GetAncestor(GA_ROOTOWNER)
;      沿 owner 链解析终端根窗口（WT 下为 CASCADIA 主窗口，conhost 下即其本身）

TARGET_PROCESS       := "wom-cli.exe"
GA_ROOTOWNER         := 3   ; GetAncestor 标志：沿父/owner 链直达根窗口
PSEUDO_CONSOLE_CLASS := "PseudoConsoleWindow"

!Space:: FocusTargetWindow()

FocusTargetWindow() {
    global TARGET_PROCESS
    pid := ProcessExist(TARGET_PROCESS)
    if !pid {
        return
    }
    hwnd := FindOwnVisibleWindow(pid) || GetTerminalRootWindow(pid)
    if hwnd
        ActivateWindow(hwnd)
}

; 目标进程自身的可见顶层窗口。
; PseudoConsoleWindow 同样挂在目标进程名下，须按类名排除。
FindOwnVisibleWindow(pid) {
    for hwnd in WinGetList("ahk_pid " pid) {
        if IsActivatableWindow(hwnd)
            return hwnd
    }
    return 0
}

; 附加到目标进程的控制台并解析终端根窗口，随后立即 FreeConsole
; （只摘除刚附加的控制台；脚本自身已挂控制台时 AttachConsole 必失败，直接放弃）
GetTerminalRootWindow(pid) {
    global GA_ROOTOWNER
    if !DllCall("AttachConsole", "UInt", pid, "Int")
        return 0
    hwnd := DllCall("GetConsoleWindow", "Ptr")
    root := DllCall("GetAncestor", "Ptr", hwnd, "UInt", GA_ROOTOWNER, "Ptr")
    DllCall("FreeConsole")
    return IsActivatableWindow(root) ? root : 0
}

; 可见且非伪控制台(PseudoConsoleWindow)的窗口方可激活
IsActivatableWindow(hwnd) {
    global PSEUDO_CONSOLE_CLASS
    return hwnd && DllCall("IsWindowVisible", "Ptr", hwnd, "Int")
        && WinGetClass("ahk_id " hwnd) != PSEUDO_CONSOLE_CLASS
}

; 最小化时先还原再激活
ActivateWindow(hwnd) {
    if DllCall("IsIconic", "Ptr", hwnd, "Int")
        WinRestore("ahk_id " hwnd)
    WinActivate("ahk_id " hwnd)
}