//! "End task" for a dock icon: force-closes the app like Task Manager does.

use std::collections::HashSet;

/// Processes that hold up the shell or several apps at once. Ending one of
/// them would take down far more than the icon the user clicked.
const NEVER_END: &[&str] = &[
    "explorer.exe",
    "applicationframehost.exe",
    "dwm.exe",
    "csrss.exe",
    "winlogon.exe",
    "svchost.exe",
    "sihost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "textinputhost.exe",
    "lsass.exe",
    "services.exe",
    "smss.exe",
    "wininit.exe",
];

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase()
}

fn protected(path: &str) -> bool {
    NEVER_END.contains(&file_name(path).as_str())
}

/// Every running process whose executable is `exe` (compared without case).
unsafe fn processes_of(exe: &str) -> Vec<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let wanted_name = file_name(exe);
    let wanted = exe.to_lowercase();
    let mut pids = Vec::new();
    let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
        return pids;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    if Process32FirstW(snapshot, &mut entry).is_ok() {
        loop {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            // Cheap name filter first, then the full path to tell apart two
            // programs that share an executable name.
            if name == wanted_name {
                if let Some(path) = crate::commands::process_image_path(entry.th32ProcessID) {
                    if path.to_lowercase() == wanted {
                        pids.push(entry.th32ProcessID);
                    }
                }
            }
            if Process32NextW(snapshot, &mut entry).is_err() {
                break;
            }
        }
    }
    let _ = CloseHandle(snapshot);
    pids
}

unsafe fn terminate(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
        return false;
    };
    let ok = TerminateProcess(handle, 1).is_ok();
    let _ = CloseHandle(handle);
    ok
}

/// Ends the processes behind a dock item: the ones owning its windows, plus
/// every other process of the same executable (an app's helpers and
/// background copies). Returns how many were ended.
#[tauri::command]
pub async fn end_task(hwnds: Vec<isize>, path: Option<String>) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

        let own = std::process::id();
        let mut pids: HashSet<u32> = HashSet::new();
        for hwnd in &hwnds {
            let mut pid = 0u32;
            GetWindowThreadProcessId(HWND(*hwnd as *mut _), Some(&mut pid));
            if pid != 0 {
                pids.insert(pid);
            }
        }
        if let Some(exe) = path
            .as_deref()
            .filter(|p| p.to_lowercase().ends_with(".exe") && !protected(p))
        {
            pids.extend(processes_of(exe));
        }

        let mut ended = 0u32;
        let mut refused = Vec::new();
        for pid in pids {
            if pid == own || pid <= 4 {
                continue;
            }
            let Some(image) = crate::commands::process_image_path(pid) else {
                continue;
            };
            if protected(&image) || file_name(&image) == "bloom.exe" {
                refused.push(file_name(&image));
                continue;
            }
            if terminate(pid) {
                ended += 1;
            }
        }
        crate::diagnostics::record(
            "end_task",
            &format!("ended={ended} refused={}", refused.join(",")),
        );
        if ended == 0 && !refused.is_empty() {
            return Err(format!("protected: {}", refused.join(", ")));
        }
        Ok(ended)
    })
    .await
    .map_err(|e| e.to_string())?
}
