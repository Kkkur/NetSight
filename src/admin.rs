use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, w};

use crate::run_hidden;

const TASK: &str = "NetSight";

fn system32(exe: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(exe)
}

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() }.as_bool()
}

pub fn task_state() -> Option<bool> {
    let out = run_hidden(&system32("schtasks.exe"), &["/query", "/tn", TASK, "/fo", "csv", "/nh"])?;
    out.contains(TASK).then(|| !out.contains("Disabled") && !out.contains("Deshabilitado"))
}

pub fn set_task_enabled(on: bool) {
    let _ = run_hidden(&system32("schtasks.exe"), &["/change", "/tn", TASK, if on { "/enable" } else { "/disable" }]);
}

pub fn request_install() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let args = HSTRING::from(format!("--install {}", std::process::id()));
    let r = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &args, None, SW_HIDE) };
    r.0 as isize > 32
}

pub fn install() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string().replace('\'', "''");
    let script = format!(
        "$a = New-ScheduledTaskAction -Execute '{exe}' -Argument '--collect'
         $t = New-ScheduledTaskTrigger -AtLogOn -User \"$env:USERDOMAIN\\$env:USERNAME\"
         $p = New-ScheduledTaskPrincipal -UserId \"$env:USERDOMAIN\\$env:USERNAME\" -LogonType Interactive -RunLevel Highest
         $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew
         Register-ScheduledTask -TaskName '{TASK}' -Action $a -Trigger $t -Principal $p -Settings $s -Force | Out-Null
         Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'NetSight' -ErrorAction SilentlyContinue"
    );
    let _ = run_hidden(&system32(r"WindowsPowerShell\v1.0\powershell.exe"), &["-NoProfile", "-NonInteractive", "-Command", &script]);
    for _ in 0..50 {
        if !crate::collect::is_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let _ = run_hidden(&system32("schtasks.exe"), &["/run", "/tn", TASK]);
}
