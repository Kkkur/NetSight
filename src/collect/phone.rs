use std::collections::HashMap;
use std::path::PathBuf;

use crate::run_hidden;

pub fn find_adb() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join(r"Android\Sdk\platform-tools\adb.exe"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|p| p.join("adb.exe")));
    }
    candidates.into_iter().find(|p| p.is_file())
}

#[derive(Default, Clone)]
pub struct Signal {
    pub lte_rsrp: Option<i64>,
    pub lte_sinr: Option<i64>,
    pub nr_rsrp: Option<i64>,
    pub nr_sinr: Option<i64>,
}

#[derive(Default)]
pub struct Delta {
    pub mob_rx: i64,
    pub mob_tx: i64,
    pub teth_rx: i64,
    pub teth_tx: i64,
}

pub struct Phone {
    adb: PathBuf,
    pub model: String,
    pub carrier: String,
    pub net: String,
    pub cycle_day: Option<i64>,
    prev_ifaces: HashMap<String, (u64, u64)>,
    prev_uids: Option<HashMap<i64, (i64, i64)>>,
    packages: HashMap<i64, String>,
}

impl Phone {
    pub fn connect(adb: &PathBuf) -> Option<Self> {
        let state = run_hidden(adb, &["get-state"])?;
        if state.trim() != "device" {
            return None;
        }
        let mut phone = Phone {
            adb: adb.clone(),
            model: String::new(),
            carrier: String::new(),
            net: String::new(),
            cycle_day: None,
            prev_ifaces: HashMap::new(),
            prev_uids: None,
            packages: HashMap::new(),
        };
        phone.refresh_info();
        phone.cycle_day = phone.read_cycle_day();
        Some(phone)
    }

    fn shell(&self, cmd: &str) -> Option<String> {
        run_hidden(&self.adb, &["shell", cmd]).filter(|s| !s.is_empty())
    }

    pub fn refresh_info(&mut self) {
        if let Some(out) = self.shell(
            "getprop ro.product.marketname; getprop ro.product.model; getprop gsm.operator.alpha; getprop gsm.network.type",
        ) {
            let l: Vec<&str> = out.lines().collect();
            let get = |i: usize| l.get(i).map(|s| s.trim().trim_end_matches(',').to_string()).unwrap_or_default();
            self.model = if get(0).is_empty() { get(1) } else { get(0) };
            self.carrier = get(2).split(',').next().unwrap_or("").to_string();
            self.net = get(3).split(',').next().unwrap_or("").to_string();
        }
    }

    fn read_cycle_day(&self) -> Option<i64> {
        let out = self.shell("dumpsys netpolicy | grep -m1 'matchRule=CARRIER'")?;
        let i = out.find("start=")? + "start=".len();
        out.get(i + 8..i + 10)?.parse().ok()
    }

    pub fn sample(&mut self) -> Option<(Delta, Signal)> {
        let out = self.shell("cat /proc/net/dev; dumpsys telephony.registry | grep -m1 mSignalStrength")?;
        let mut delta = Delta::default();
        let mut seen = 0;
        let mut ifaces = HashMap::new();
        for line in out.lines() {
            let Some((name, rest)) = line.trim().split_once(':') else { continue };
            let f: Vec<u64> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if f.len() < 9 {
                continue;
            }
            seen += 1;
            let is_mobile = name.starts_with("ccmni") || name.starts_with("rmnet");
            let is_tether = name.starts_with("rndis") || name.starts_with("ncm");
            if !is_mobile && !is_tether {
                continue;
            }
            let (rx, tx) = (f[0], f[8]);
            ifaces.insert(name.to_string(), (rx, tx));
            if let Some(&(prx, ptx)) = self.prev_ifaces.get(name) {
                let drx = rx.checked_sub(prx).unwrap_or(0) as i64;
                let dtx = tx.checked_sub(ptx).unwrap_or(0) as i64;
                if is_mobile {
                    delta.mob_rx += drx;
                    delta.mob_tx += dtx;
                } else {
                    delta.teth_rx += drx;
                    delta.teth_tx += dtx;
                }
            }
        }
        if seen == 0 {
            return None;
        }
        self.prev_ifaces = ifaces;
        Some((delta, parse_signal(&out)))
    }

    pub fn app_deltas(&mut self) -> Vec<(String, i64, i64)> {
        let Some(out) = self.shell("dumpsys netstats --poll >/dev/null; dumpsys netstats --uid") else { return Vec::new() };
        let cur = parse_uid_stats(&out);
        let mut result = Vec::new();
        if let Some(prev) = &self.prev_uids {
            let mut missing = false;
            for (&uid, &(rx, tx)) in &cur {
                let (prx, ptx) = prev.get(&uid).copied().unwrap_or((rx, tx));
                let (drx, dtx) = ((rx - prx).max(0), (tx - ptx).max(0));
                if drx + dtx > 0 {
                    if !self.packages.contains_key(&uid) && uid >= 10000 {
                        missing = true;
                    }
                    result.push((uid, drx, dtx));
                }
            }
            if missing || self.packages.is_empty() {
                self.load_packages();
            }
        } else {
            self.load_packages();
        }
        self.prev_uids = Some(cur);
        result.into_iter().map(|(uid, rx, tx)| (self.app_name(uid), rx, tx)).collect()
    }

    fn load_packages(&mut self) {
        let Some(out) = self.shell("cmd package list packages -U") else { return };
        for line in out.lines() {
            let Some(rest) = line.strip_prefix("package:") else { continue };
            let Some((pkg, uid)) = rest.split_once(" uid:") else { continue };
            for u in uid.split(',') {
                if let Ok(u) = u.trim().parse::<i64>() {
                    let e = self.packages.entry(u).or_insert_with(|| pkg.to_string());
                    if pkg.len() < e.len() {
                        *e = pkg.to_string();
                    }
                }
            }
        }
    }

    pub fn third_party_uids(&self) -> Vec<i64> {
        let out = self.shell("cmd package list packages -3 -U").unwrap_or_default();
        let mut uids: Vec<i64> = out
            .lines()
            .filter_map(|l| l.rsplit_once(" uid:").and_then(|(_, u)| u.split(',').next()?.trim().parse().ok()))
            .collect();
        uids.sort_unstable();
        uids.dedup();
        uids
    }

    pub fn restricted_uids(&self) -> Vec<i64> {
        let out = self.shell("cmd netpolicy list restrict-background-blacklist").unwrap_or_default();
        out.split_once(':').map(|(_, r)| r.split_whitespace().filter_map(|u| u.parse().ok()).collect()).unwrap_or_default()
    }

    pub fn set_restricted(&self, uids: &[i64], restrict: bool) {
        let verb = if restrict { "add" } else { "remove" };
        for chunk in uids.chunks(40) {
            let cmd: Vec<String> = chunk.iter().map(|u| format!("cmd netpolicy {verb} restrict-background-blacklist {u}")).collect();
            let _ = self.shell(&(cmd.join("; ") + "; echo ok"));
        }
    }

    fn app_name(&self, uid: i64) -> String {
        match uid {
            -5 => "Tethering (to PC)".into(),
            0 => "Android kernel / root".into(),
            1000 => "Android system".into(),
            1073 => "Tethering service".into(),
            _ => self.packages.get(&uid).cloned().unwrap_or_else(|| format!("uid {uid}")),
        }
    }
}

fn num_after(s: &str, key: &str) -> Option<i64> {
    let i = s.find(key)? + key.len();
    let rest = s[i..].trim_start_matches([' ', '=']);
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn signal_value(s: &str, key: &str) -> Option<i64> {
    num_after(s, key).filter(|v| v.abs() < 1000)
}

fn parse_signal(out: &str) -> Signal {
    let Some(line) = out.lines().find(|l| l.contains("mSignalStrength")) else { return Signal::default() };
    let lte = line.find("mLte=").map(|i| &line[i..]).unwrap_or("");
    let lte = &lte[..lte.find("mNr=").unwrap_or(lte.len())];
    let nr = line.find("mNr=").map(|i| &line[i..]).unwrap_or("");
    Signal {
        lte_rsrp: signal_value(lte, "rsrp="),
        lte_sinr: signal_value(lte, "rssnr="),
        nr_rsrp: signal_value(nr, "ssRsrp"),
        nr_sinr: signal_value(nr, "ssSinr"),
    }
}

fn parse_uid_stats(out: &str) -> HashMap<i64, (i64, i64)> {
    let mut map: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut in_uid = false;
    let mut current: Option<i64> = None;
    for line in out.lines() {
        if line.starts_with("UID stats:") {
            in_uid = true;
            continue;
        }
        if !in_uid {
            continue;
        }
        if !line.starts_with(' ') && !line.is_empty() {
            break;
        }
        if line.contains("ident=[") {
            current = None;
            let mobile = line.contains("{type=0,");
            let untagged = line.contains("tag=0x0");
            if mobile && untagged {
                current = num_after(line, " uid=");
            }
            continue;
        }
        if let Some(uid) = current {
            if let (Some(rb), Some(tb)) = (num_after(line, "rb="), num_after(line, "tb=")) {
                let e = map.entry(uid).or_default();
                e.0 += rb;
                e.1 += tb;
            }
        }
    }
    map
}
