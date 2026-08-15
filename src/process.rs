use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

pub fn parent(target_pid: u32) -> Option<u32> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    if !(unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok()) {
        return None;
    }

    loop {
        if entry.th32ProcessID == target_pid {
            return Some(entry.th32ParentProcessID);
        }

        if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
            break;
        }
    }

    None
}

pub fn find_by_name(name: &str) -> Option<u32> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    if !(unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok()) {
        return None;
    }

    loop {
        let exe = String::from_utf16_lossy(&entry.szExeFile);
        let exe = exe.trim_end_matches('\0');

        if exe.eq_ignore_ascii_case(name) {
            return Some(entry.th32ProcessID);
        }

        if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
            break;
        }
    }

    None
}
