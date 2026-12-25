//! Подоконник 6.1.4: программа сама записывает в журнал, сколько процессора и памяти берёт каждый её процесс.
//! Раньше об этом можно было судить только по скриншоту диспетчера задач, где все процессы — одной строкой.
//! Замеры — за первую и вторую минуту после запуска, потом раз в 10 минут; между ними модуль ничего не делает.
//! Здесь же — один раз после запуска вернуть Windows память, которая понадобилась только для него.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub fn start() {
    std::thread::spawn(|| {
        // первые секунды создаются окна — считаем с пятой: видно и сам запуск, и что после него
        std::thread::sleep(Duration::from_secs(5));
        let mut before = snapshot();
        let mut threads = thread_times();
        let mut at = Instant::now();
        let mut waits = [55, 60].into_iter();
        loop {
            let wait = waits.next();
            std::thread::sleep(Duration::from_secs(wait.unwrap_or(600)));
            let now = snapshot();
            let secs = at.elapsed().as_secs_f64();
            at = Instant::now();
            let next = thread_times();
            // компьютер спал: средняя цифра за всё это время ничего не значит
            if secs < wait.unwrap_or(600) as f64 + 120.0 {
                log::info!("{}", report(&before, &now, secs));
                log::info!("Подоконник: потоки программы: {}", busiest(&threads, &next, secs));
            }
            before = now;
            threads = next;
            if wait.is_some() {
                release_startup_memory();
            }
        }
    });
}

/// время процессора каждого потока программы: номер → (имя, мс)
fn thread_times() -> HashMap<u32, (String, u64)> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows::Win32::System::Threading::{
        GetThreadDescription, GetThreadTimes, OpenThread, THREAD_QUERY_LIMITED_INFORMATION,
    };

    let mut out = HashMap::new();
    let me = std::process::id();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return out };
        let mut e = THREADENTRY32 { dwSize: std::mem::size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(snap, &mut e).is_ok();
        while more {
            if e.th32OwnerProcessID == me
                && let Ok(h) = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, e.th32ThreadID)
            {
                let (mut a, mut b, mut kernel, mut user) =
                    (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                if GetThreadTimes(h, &mut a, &mut b, &mut kernel, &mut user).is_ok() {
                    let ms = |t: FILETIME| (((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64) / 10_000;
                    let name = GetThreadDescription(h)
                        .ok()
                        .map(|p| {
                            let s = p.to_string().unwrap_or_default();
                            let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(p.0 as *mut _)));
                            s
                        })
                        .unwrap_or_default();
                    out.insert(e.th32ThreadID, (name, ms(kernel) + ms(user)));
                }
                let _ = CloseHandle(h);
            }
            more = Thread32Next(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// самые занятые потоки, % одного ядра
fn busiest(before: &HashMap<u32, (String, u64)>, now: &HashMap<u32, (String, u64)>, secs: f64) -> String {
    let mut by_name: BTreeMap<String, u64> = BTreeMap::new();
    for (id, (name, ms)) in now {
        let used = ms.saturating_sub(before.get(id).map_or(0, |b| b.1));
        let name = if name.is_empty() { format!("без имени {id}") } else { name.clone() };
        *by_name.entry(name).or_default() += used;
    }
    let mut list: Vec<_> = by_name.into_iter().filter(|(_, ms)| *ms > 0).collect();
    list.sort_by_key(|(_, ms)| std::cmp::Reverse(*ms));
    let top: Vec<String> =
        list.iter().take(12).map(|(n, ms)| format!("{n} {:.1}%", *ms as f64 / 10.0 / secs.max(0.001))).collect();
    format!("{} шт., {}", now.len(), top.join(", "))
}

/// Запуск читает списки программ, значки, обои и уведомления: десятки мегабайт, которые потом не нужны, но Windows
/// забирает их обратно только минут через десять. Отдаём сразу; что ещё понадобится, вернётся само
fn release_startup_memory() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    if let Err(e) = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) } {
        log::debug!("память после запуска не отдалась: {e}");
    }
}

struct Proc {
    kind: String,
    cpu_ms: u64,
    memory: u64,
}

fn snapshot() -> HashMap<u32, Proc> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory().with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let me = std::process::id();
    let parents: HashMap<u32, u32> = sys
        .processes()
        .iter()
        .filter_map(|(pid, p)| Some((pid.as_u32(), p.parent()?.as_u32())))
        .collect();
    let ours = |mut pid: u32| {
        for _ in 0..8 {
            if pid == me {
                return true;
            }
            match parents.get(&pid) {
                Some(p) => pid = *p,
                None => return false,
            }
        }
        false
    };
    sys.processes()
        .iter()
        .filter_map(|(pid, p)| {
            let pid = pid.as_u32();
            let name = p.name().to_string_lossy().to_lowercase();
            let kind = if pid == me {
                "программа".to_string()
            } else if name.starts_with("slu-service") {
                "служба".to_string()
            } else if name == "msedgewebview2.exe" && ours(pid) {
                webview_kind(p.cmd().iter().map(|a| a.to_string_lossy()))
            } else {
                return None;
            };
            Some((pid, Proc { kind, cpu_ms: p.accumulated_cpu_time(), memory: private_memory(pid).unwrap_or(p.memory()) }))
        })
        .collect()
}

fn webview_kind<S: AsRef<str>>(args: impl Iterator<Item = S>) -> String {
    let (mut kind, mut sub) = (None, None);
    for a in args {
        if let Some(t) = a.as_ref().strip_prefix("--type=") {
            kind = Some(t.to_string());
        } else if let Some(t) = a.as_ref().strip_prefix("--utility-sub-type=") {
            sub = Some(t.split('.').next().unwrap_or(t).to_string());
        }
    }
    match (kind.as_deref(), sub) {
        (None, _) => "браузер".into(),
        (Some("gpu-process"), _) => "видеокарта".into(),
        (Some("renderer"), _) => "страницы".into(),
        (Some("utility"), Some(s)) => s,
        (Some(k), _) => k.into(),
    }
}

/// та же цифра, что в диспетчере задач: своя память процесса без общей с другими
fn private_memory(pid: u32) -> Option<u64> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
    use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

    let handle = crate::windows_api::WindowsApi::open_process(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut info = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    info.cb = size;
    // Windows 10 до 22H2 этой структуры не знает — тогда берём обычную цифру
    unsafe { GetProcessMemoryInfo(*handle, &mut info as *mut _ as *mut _, size) }.ok()?;
    (info.PrivateWorkingSetSize > 0).then_some(info.PrivateWorkingSetSize as u64)
}

fn report(before: &HashMap<u32, Proc>, now: &HashMap<u32, Proc>, secs: f64) -> String {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    // вид процесса → (штук, МБ, % всего процессора)
    let mut kinds: BTreeMap<&str, (u32, f64, f64)> = BTreeMap::new();
    for (pid, p) in now {
        let used = before.get(pid).map_or(p.cpu_ms, |b| p.cpu_ms.saturating_sub(b.cpu_ms)) as f64;
        let e = kinds.entry(&p.kind).or_default();
        e.0 += 1;
        e.1 += p.memory as f64 / 1_048_576.0;
        e.2 += used / 10.0 / secs.max(0.001) / cores;
    }
    let (mb, cpu) = kinds.values().fold((0.0, 0.0), |s, k| (s.0 + k.1, s.1 + k.2));
    let mut list: Vec<_> = kinds.into_iter().collect();
    list.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    let parts: Vec<String> = list.iter().map(|(k, v)| format!("{k}×{} {:.0} МБ {:.2}%", v.0, v.1, v.2)).collect();
    format!(
        "Подоконник: замер за {secs:.0} с: {mb:.0} МБ, {cpu:.2}% процессора | {} | обои {}",
        parts.join(", "),
        if super::wall_park::parked() { "выгружены" } else { "работают" }
    )
}
