#![windows_subsystem = "windows"]

// Vita Theme Architect ZH Launcher
// 启动官方 vitaThemeArchitect.exe，在不修改任何磁盘文件的前提下，
// 于进程内存中把界面英文按等长 UTF-8 字节替换为中文，然后恢复运行。
// 官方构建的完整性校验、社区浏览器、在线更新等功能均不受影响。

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;

mod table;

type HANDLE = isize;
type DWORD = u32;
type BOOL = i32;
type LPVOID = *mut core::ffi::c_void;
type LPCVOID = *const core::ffi::c_void;

const CREATE_SUSPENDED: DWORD = 0x0000_0004;
const PAGE_READWRITE: DWORD = 0x04;
const PAGE_SIZE: usize = 4096;

#[repr(C)]
struct StartupInfoW {
    cb: DWORD,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: DWORD,
    dw_y: DWORD,
    dw_x_size: DWORD,
    dw_y_size: DWORD,
    dw_x_count_chars: DWORD,
    dw_y_count_chars: DWORD,
    dw_fill_attribute: DWORD,
    dw_flags: DWORD,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: HANDLE,
    h_std_output: HANDLE,
    h_std_error: HANDLE,
}

#[repr(C)]
struct ProcessInformation {
    h_process: HANDLE,
    h_thread: HANDLE,
    dw_process_id: DWORD,
    dw_thread_id: DWORD,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateProcessW(
        app_name: *const u16,
        command_line: *mut u16,
        proc_attrs: LPVOID,
        thread_attrs: LPVOID,
        inherit_handles: BOOL,
        creation_flags: DWORD,
        env: LPVOID,
        current_dir: *const u16,
        startup_info: *const StartupInfoW,
        proc_info: *mut ProcessInformation,
    ) -> BOOL;
    fn ResumeThread(h: HANDLE) -> DWORD;
    fn ReadProcessMemory(
        h: HANDLE,
        addr: LPCVOID,
        buf: LPVOID,
        size: usize,
        read: *mut usize,
    ) -> BOOL;
    fn WriteProcessMemory(
        h: HANDLE,
        addr: LPVOID,
        buf: LPCVOID,
        size: usize,
        written: *mut usize,
    ) -> BOOL;
    fn VirtualProtectEx(h: HANDLE, addr: LPVOID, size: usize, new_protect: DWORD, old: *mut DWORD)
        -> BOOL;
    fn CloseHandle(h: HANDLE) -> BOOL;
    fn GetModuleFileNameW(h: HANDLE, buf: *mut u16, size: DWORD) -> DWORD;
    fn GetLastError() -> DWORD;
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        h: HANDLE,
        class: u32,
        info: LPVOID,
        len: u32,
        ret: *mut u32,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, ty: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    OsString::from(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn msgbox(text: &str, caption: &str) {
    let t = wide(text);
    let c = wide(caption);
    unsafe {
        MessageBoxW(0, t.as_ptr(), c.as_ptr(), 0x0000_0040);
    }
}

fn own_dir() -> PathBuf {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(0, buf.as_mut_ptr(), buf.len() as DWORD) };
    let path = OsString::from_wide(&buf[..n as usize]);
    let p = PathBuf::from(path);
    p.parent().map(|x| x.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
}

fn main() {
    let dir = own_dir();
    let mut candidates: Vec<PathBuf> = Vec::new();
    for arg in std::env::args().skip(1) {
        let p = PathBuf::from(arg);
        if p.is_file() {
            candidates.push(p);
        }
    }
    candidates.push(dir.join("app").join("vitaThemeArchitect.exe"));
    candidates.push(dir.join("vitaThemeArchitect.exe"));

    let target = match candidates.into_iter().find(|p| p.is_file()) {
        Some(p) => p,
        None => {
            msgbox(
                "未找到 vitaThemeArchitect.exe。\n\n请把本启动器放在 Vita Theme Architect 的安装目录下（与 app 文件夹同级）。",
                "Vita Theme Architect 中文启动器",
            );
            return;
        }
    };

    let (ok, mismatch, failed, imagebase) = launch(&target);

    if ok == 0 {
        msgbox(
            &format!(
                "应用已启动，但未能匹配到界面文本（表内条目 {} 条全部不匹配）。\n\n通常意味着 Vita Theme Architect 的版本与本启动器内置的文本表不一致，请更新启动器。",
                table::TABLE.len()
            ),
            "Vita Theme Architect 中文启动器",
        );
    } else if (mismatch + failed) > 0 {
        write_log(&format!(
            "target={:?}\nimagebase={:#x}\nok={} mismatch={} failed={}",
            target, imagebase, ok, mismatch, failed
        ));
    }
}

fn write_log(s: &str) {
    let _ = std::fs::write(own_dir().join("vta_zh_launcher.log"), s);
}

/// 调试开关：同目录下 vta_zh_debug.cfg 支持
///   minlen=N        只替换原文长度 >= N 的条目
///   maxlen=N        只替换原文长度 <= N 的条目
///   skip=Home,Lock  排除指定原文
fn debug_filter() -> (usize, usize, Vec<String>) {
    let mut minlen = 0usize;
    let mut maxlen = usize::MAX;
    let mut skip: Vec<String> = Vec::new();
    if let Ok(txt) = std::fs::read_to_string(own_dir().join("vta_zh_debug.cfg")) {
        for line in txt.lines() {
            let line = line.trim_end_matches('\r');
            if let Some(v) = line.strip_prefix("minlen=") {
                minlen = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("maxlen=") {
                maxlen = v.trim().parse().unwrap_or(usize::MAX);
            } else if let Some(v) = line.strip_prefix("skip=") {
                skip = v.split(';').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
            }
        }
    }
    (minlen, maxlen, skip)
}

fn launch(target: &Path) -> (usize, usize, usize, usize) {
    let (minlen, maxlen, skip_list) = debug_filter();
    let accept = |en: &[u8]| -> bool {
        if en.len() < minlen || en.len() > maxlen {
            return false;
        }
        if !skip_list.is_empty() {
            let s = String::from_utf8_lossy(en).to_string();
            if skip_list.iter().any(|x| *x == s) {
                return false;
            }
        }
        true
    };
    let exe_w = target.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut cmd: Vec<u16> = vec!['"' as u16];
    cmd.extend(target.as_os_str().encode_wide());
    cmd.push('"' as u16);
    cmd.push(0);

    let workdir = target.parent().unwrap_or(Path::new("."));
    let wd_w = workdir.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();

    let mut si = StartupInfoW {
        cb: std::mem::size_of::<StartupInfoW>() as DWORD,
        lp_reserved: ptr::null_mut(),
        lp_desktop: ptr::null_mut(),
        lp_title: ptr::null_mut(),
        dw_x: 0,
        dw_y: 0,
        dw_x_size: 0,
        dw_y_size: 0,
        dw_x_count_chars: 0,
        dw_y_count_chars: 0,
        dw_fill_attribute: 0,
        dw_flags: 0,
        w_show_window: 0,
        cb_reserved2: 0,
        lp_reserved2: ptr::null_mut(),
        h_std_input: 0,
        h_std_output: 0,
        h_std_error: 0,
    };
    let mut pi = ProcessInformation {
        h_process: 0,
        h_thread: 0,
        dw_process_id: 0,
        dw_thread_id: 0,
    };

    let created = unsafe {
        CreateProcessW(
            exe_w.as_ptr(),
            cmd.as_mut_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            CREATE_SUSPENDED,
            ptr::null_mut(),
            wd_w.as_ptr(),
            &si,
            &mut pi,
        )
    };

    if created == 0 {
        let e = unsafe { GetLastError() };
        msgbox(
            &format!("启动失败，错误码 {}。", e),
            "Vita Theme Architect 中文启动器",
        );
        return (0, 0, 0, 0);
    }

    let h = pi.h_process;

    // 从 PEB 取映像基址（NtQueryInformationProcess -> ProcessBasicInformation）
    let mut pbi = [0u8; 48];
    let mut ret: u32 = 0;
    let status = unsafe {
        NtQueryInformationProcess(h, 0, pbi.as_mut_ptr() as LPVOID, 48, &mut ret)
    };
    if status < 0 {
        unsafe {
            ResumeThread(pi.h_thread);
            CloseHandle(pi.h_thread);
            CloseHandle(h);
        }
        msgbox(
            "无法读取进程信息，已按原版启动。",
            "Vita Theme Architect 中文启动器",
        );
        return (0, 0, 0, 0);
    }
    let peb = usize::from_le_bytes(pbi[8..16].try_into().unwrap());
    let mut base_buf = [0u8; 8];
    let mut read = 0usize;
    unsafe {
        ReadProcessMemory(
            h,
            (peb + 0x10) as LPCVOID,
            base_buf.as_mut_ptr() as LPVOID,
            8,
            &mut read,
        );
    }
    let imagebase = usize::from_le_bytes(base_buf);

    let mut ok = 0usize;
    let mut mismatch = 0usize;
    let mut failed = 0usize;

    if imagebase != 0 {
        // 先按页把目标区域改为可写，记下原保护属性
        let mut pages: Vec<(usize, DWORD)> = Vec::new();
        for &(rva, en, _) in table::TABLE {
            if !accept(en) {
                continue;
            }
            let va = imagebase + rva as usize;
            let start = va & !(PAGE_SIZE - 1);
            let end = (va + en.len() + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            let mut p = start;
            while p < end {
                if !pages.iter().any(|&(q, _)| q == p) {
                    let mut old: DWORD = 0;
                    let r = unsafe {
                        VirtualProtectEx(h, p as LPVOID, PAGE_SIZE, PAGE_READWRITE, &mut old)
                    };
                    if r != 0 {
                        pages.push((p, old));
                    }
                }
                p += PAGE_SIZE;
            }
            if pages.len() > 4096 {
                break;
            }
        }

        for &(rva, en, zh) in table::TABLE {
            if !accept(en) {
                continue;
            }
            let addr = (imagebase + rva as usize) as LPVOID;
            let mut buf = vec![0u8; en.len()];
            let mut got = 0usize;
            let r = unsafe {
                ReadProcessMemory(h, addr as LPCVOID, buf.as_mut_ptr() as LPVOID, en.len(), &mut got)
            };
            if r == 0 || buf != en {
                mismatch += 1;
                continue;
            }
            let mut written = 0usize;
            let w = unsafe {
                WriteProcessMemory(h, addr, zh.as_ptr() as LPCVOID, zh.len(), &mut written)
            };
            if w == 0 || written != zh.len() {
                failed += 1;
            } else {
                ok += 1;
            }
        }

        // 恢复原页保护
        for (p, old) in pages {
            let mut tmp: DWORD = 0;
            unsafe {
                VirtualProtectEx(h, p as LPVOID, PAGE_SIZE, old, &mut tmp);
            }
        }
    }

    unsafe {
        ResumeThread(pi.h_thread);
        CloseHandle(pi.h_thread);
        CloseHandle(h);
    }

    if mismatch > 0 || failed > 0 {
        write_log(&format!(
            "target={:?}\nimagebase={:#x}\nok={} mismatch={} failed={}",
            target, imagebase, ok, mismatch, failed
        ));
    }

    (ok, mismatch, failed, imagebase)
}
