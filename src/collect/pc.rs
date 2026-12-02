use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestInterface, GetBestRoute, GetIfEntry2, ICMP_ECHO_REPLY, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
    MIB_IF_ROW2, MIB_IPFORWARDROW,
};

pub struct Iface {
    pub index: u32,
    pub name: String,
    pub kind: &'static str,
    pub rx: u64,
    pub tx: u64,
    pub gateway: Option<u32>,
}

pub fn ipv4(a: [u8; 4]) -> u32 {
    u32::from_ne_bytes(a)
}

pub fn best_iface() -> Option<Iface> {
    let dest = ipv4([8, 8, 8, 8]);
    let mut index = 0u32;
    if unsafe { GetBestInterface(dest, &mut index) } != 0 {
        return None;
    }
    let mut row = MIB_IF_ROW2 { InterfaceIndex: index, ..Default::default() };
    if unsafe { GetIfEntry2(&mut row) }.is_err() {
        return None;
    }
    let desc = &row.Description;
    let len = desc.iter().position(|&c| c == 0).unwrap_or(desc.len());
    let name = String::from_utf16_lossy(&desc[..len]);
    let lower = name.to_lowercase();
    let kind = if lower.contains("ndis") || lower.contains("android") || lower.contains("iphone") || lower.contains("apple mobile") {
        "Phone USB tether"
    } else if row.Type == 71 {
        "Wi-Fi"
    } else {
        "Ethernet"
    };
    let mut route = MIB_IPFORWARDROW::default();
    let gateway = (unsafe { GetBestRoute(dest, None, &mut route) } == 0)
        .then_some(route.dwForwardNextHop)
        .filter(|&g| g != 0);
    Some(Iface { index, name, kind, rx: row.InOctets, tx: row.OutOctets, gateway })
}

pub struct Pinger(HANDLE);

#[repr(C, align(8))]
struct ReplyBuf([u8; 256]);

impl Pinger {
    pub fn new() -> Option<Self> {
        unsafe { IcmpCreateFile() }.ok().map(Pinger)
    }

    pub fn ping(&self, addr: u32, timeout_ms: u32) -> Option<u32> {
        let data = [0x61u8; 32];
        let mut buf = ReplyBuf([0; 256]);
        let n = unsafe {
            IcmpSendEcho(
                self.0,
                addr,
                data.as_ptr().cast(),
                data.len() as u16,
                None,
                buf.0.as_mut_ptr().cast(),
                buf.0.len() as u32,
                timeout_ms,
            )
        };
        if n == 0 {
            return None;
        }
        let reply = unsafe { &*(buf.0.as_ptr() as *const ICMP_ECHO_REPLY) };
        (reply.Status == 0).then_some(reply.RoundTripTime)
    }
}

impl Drop for Pinger {
    fn drop(&mut self) {
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}
