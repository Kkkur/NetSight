use std::collections::HashMap;
use std::sync::Mutex;

use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, ControlTraceW, EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_RECORD, EVENT_TRACE_CONTROL_STOP,
    EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW,
    PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, ProcessTrace, StartTraceW, WNODE_FLAG_TRACED_GUID,
};
use windows::core::{GUID, PCWSTR, PWSTR};

const KERNEL_NETWORK: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
const KEYWORD_IPV4_IPV6: u64 = 0x10 | 0x20;

static COUNTS: Mutex<Option<HashMap<u32, (u64, u64)>>> = Mutex::new(None);

pub fn take() -> HashMap<u32, (u64, u64)> {
    COUNTS.lock().ok().and_then(|mut c| c.replace(HashMap::new())).unwrap_or_default()
}

unsafe extern "system" fn on_event(rec: *mut EVENT_RECORD) {
    let Some(rec) = (unsafe { rec.as_ref() }) else { return };
    let sent = match rec.EventHeader.EventDescriptor.Id {
        10 | 26 | 42 | 58 => true,
        11 | 27 | 43 | 59 => false,
        _ => return,
    };
    if rec.UserDataLength < 8 || rec.UserData.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(rec.UserData as *const u8, 8) };
    let pid = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as u64;
    if let Ok(mut c) = COUNTS.lock() {
        let e = c.get_or_insert_with(HashMap::new).entry(pid).or_default();
        if sent { e.0 += size } else { e.1 += size }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn properties(name: &[u16]) -> Vec<u64> {
    let base = size_of::<EVENT_TRACE_PROPERTIES>();
    let total = base + name.len() * 2 + 16;
    let mut buf = vec![0u64; total.div_ceil(8)];
    let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
    unsafe {
        (*p).Wnode.BufferSize = total as u32;
        (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        (*p).Wnode.ClientContext = 1;
        (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        (*p).LoggerNameOffset = base as u32;
        (*p).FlushTimer = 1;
    }
    buf
}

pub fn start() -> bool {
    let name = wide("NetSight-Network");
    let mut props = properties(&name);
    let pname = PCWSTR(name.as_ptr());
    unsafe {
        let _ = ControlTraceW(CONTROLTRACE_HANDLE::default(), pname, props.as_mut_ptr().cast(), EVENT_TRACE_CONTROL_STOP);
        let mut props = properties(&name);
        let mut handle = CONTROLTRACE_HANDLE::default();
        if StartTraceW(&mut handle, pname, props.as_mut_ptr().cast()).0 != 0 {
            return false;
        }
        if EnableTraceEx2(handle, &KERNEL_NETWORK, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, 4, KEYWORD_IPV4_IPV6, 0, 0, None).0 != 0 {
            return false;
        }
    }
    if let Ok(mut c) = COUNTS.lock() {
        *c = Some(HashMap::new());
    }
    std::thread::spawn(move || {
        let mut name = name;
        let mut log = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(name.as_mut_ptr()), ..Default::default() };
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        unsafe {
            let h = OpenTraceW(&mut log);
            let _ = ProcessTrace(&[h], None, None);
        }
    });
    true
}
