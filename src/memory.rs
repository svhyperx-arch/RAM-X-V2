use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, GetLastError, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES,
    SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES, TOKEN_QUERY,
    TokenElevation,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::SetSystemFileCacheSize;
use windows_sys::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetSystemTimes, OpenProcessToken, SetProcessWorkingSetSize,
};

// NT SYSTEM_INFORMATION_CLASS constants
const SYSTEM_FILECACHE_INFORMATION: u32 = 21; // 0x15
const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80; // 0x50

// NT SYSTEM_MEMORY_LIST_COMMAND constants
const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

const STATUS_SUCCESS: i32 = 0;

type NtSetSystemInformationFn =
    unsafe extern "system" fn(system_information_class: u32, system_information: *mut c_void, system_information_length: u32) -> i32;

type NtQuerySystemInformationFn = unsafe extern "system" fn(
    system_information_class: u32,
    system_information: *mut c_void,
    system_information_length: u32,
    return_length: *mut u32,
) -> i32;

struct NtdllApi {
    set_system_information: Option<NtSetSystemInformationFn>,
    query_system_information: Option<NtQuerySystemInformationFn>,
}

// Safety: Function pointers loaded from ntdll.dll are static process-wide symbols.
unsafe impl Send for NtdllApi {}
unsafe impl Sync for NtdllApi {}

/// Exact Windows x64 layout of SYSTEM_FILECACHE_INFORMATION (64 bytes).
#[repr(C)]
struct SystemFileCacheInformation {
    current_size: usize,
    peak_size: usize,
    page_fault_count: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    current_size_including_transition_in_pages: usize,
    peak_size_including_transition_in_pages: usize,
    transition_repurpose_count: u32,
    flags: u32,
}

/// Exact Windows 8/10/11 x64 layout of SYSTEM_MEMORY_LIST_INFORMATION (176 bytes).
#[repr(C)]
struct SystemMemoryListInformation {
    zero_page_count: usize,
    free_page_count: usize,
    modified_page_count: usize,
    modified_no_write_page_count: usize,
    bad_page_count: usize,
    page_count_by_priority: [usize; 8],
    repurposed_pages_by_priority: [usize; 8],
    modified_page_count_page_file: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub in_use_bytes: u64,
    pub standby_bytes: u64,
    pub free_bytes: u64,
    pub modified_bytes: u64,
    pub used_percent: f32,
    pub standby_exact: bool,
}

impl MemorySnapshot {
    pub fn total_gb(&self) -> f64 {
        bytes_to_gb(self.total_bytes)
    }

    pub fn in_use_gb(&self) -> f64 {
        bytes_to_gb(self.in_use_bytes)
    }

    pub fn standby_gb(&self) -> f64 {
        bytes_to_gb(self.standby_bytes)
    }

    pub fn free_gb(&self) -> f64 {
        bytes_to_gb(self.free_bytes)
    }
}

#[inline]
pub fn bytes_to_gb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurgeStep {
    EmptyWorkingSets,
    EmptySystemWorkingSet,
    EmptyModifiedPageList,
    EmptyPriority0StandbyList,
    EmptyStandbyList,
}

impl PurgeStep {
    pub const ALL: [PurgeStep; 5] = [
        PurgeStep::EmptyWorkingSets,
        PurgeStep::EmptySystemWorkingSet,
        PurgeStep::EmptyModifiedPageList,
        PurgeStep::EmptyPriority0StandbyList,
        PurgeStep::EmptyStandbyList,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            PurgeStep::EmptyWorkingSets => "Empty Working Sets",
            PurgeStep::EmptySystemWorkingSet => "Empty System Working Set",
            PurgeStep::EmptyModifiedPageList => "Empty Modified Page List",
            PurgeStep::EmptyPriority0StandbyList => "Empty Priority 0 Standby List",
            PurgeStep::EmptyStandbyList => "Empty Standby List",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Ready,
    Running,
    Done,
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SafeCleanReport {
    pub steps_ok: usize,
    pub freed_standby_bytes: u64,
    pub elapsed_ms: u128,
}

/// Computes live system-wide CPU load (%) directly via Win32 `GetSystemTimes`
/// using the idle/kernel/user tick delta since the previous sample.
pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        let _ = s.sample();
        s
    }

    pub fn sample(&mut self) -> f32 {
        let Some((idle, kernel, user)) = read_system_times() else {
            return 0.0;
        };

        if !self.initialized {
            self.prev_idle = idle;
            self.prev_kernel = kernel;
            self.prev_user = user;
            self.initialized = true;
            return 0.0;
        }

        let d_idle = idle.saturating_sub(self.prev_idle);
        let d_kernel = kernel.saturating_sub(self.prev_kernel);
        let d_user = user.saturating_sub(self.prev_user);

        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;

        // Windows GetSystemTimes kernel time includes idle time.
        let total = d_kernel.saturating_add(d_user);
        if total == 0 {
            return 0.0;
        }
        let busy = total.saturating_sub(d_idle);
        ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

#[inline]
fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_system_times() -> Option<(u64, u64, u64)> {
    let mut idle: FILETIME = unsafe { zeroed() };
    let mut kernel: FILETIME = unsafe { zeroed() };
    let mut user: FILETIME = unsafe { zeroed() };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some((
        filetime_to_u64(idle),
        filetime_to_u64(kernel),
        filetime_to_u64(user),
    ))
}

fn ntdll() -> &'static NtdllApi {
    static API: OnceLock<NtdllApi> = OnceLock::new();
    API.get_or_init(|| {
        let mut wide: Vec<u16> = "ntdll.dll".encode_utf16().collect();
        wide.push(0);

        // Safety: ntdll.dll is permanently loaded in every Win32 process.
        unsafe {
            let module = GetModuleHandleW(wide.as_ptr());
            if module.is_null() {
                return NtdllApi {
                    set_system_information: None,
                    query_system_information: None,
                };
            }

            let set_sym = GetProcAddress(module, b"NtSetSystemInformation\0".as_ptr());
            let query_sym = GetProcAddress(module, b"NtQuerySystemInformation\0".as_ptr());

            NtdllApi {
                set_system_information: set_sym
                    .map(|f| std::mem::transmute::<_, NtSetSystemInformationFn>(f)),
                query_system_information: query_sym
                    .map(|f| std::mem::transmute::<_, NtQuerySystemInformationFn>(f)),
            }
        }
    })
}

fn system_page_size() -> u64 {
    static PAGE_SIZE: OnceLock<u64> = OnceLock::new();
    *PAGE_SIZE.get_or_init(|| unsafe {
        let mut info: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut info);
        if info.dwPageSize > 0 {
            info.dwPageSize as u64
        } else {
            4096
        }
    })
}

/// Checks whether the current process token is running with Administrator elevation.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = zeroed();
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Enables the kernel token privileges required for direct memory list inspection and purging.
pub fn enable_kernel_privileges() -> (bool, bool, bool) {
    let profile = enable_privilege("SeProfileSingleProcessPrivilege");
    let quota = enable_privilege("SeIncreaseQuotaPrivilege");
    let debug = enable_privilege("SeDebugPrivilege");
    (profile, quota, debug)
}

fn enable_privilege(name: &str) -> bool {
    let mut wide_name: Vec<u16> = name.encode_utf16().collect();
    wide_name.push(0);

    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return false;
        }

        let mut luid: LUID = zeroed();
        if LookupPrivilegeValueW(null(), wide_name.as_ptr(), &mut luid) == 0 {
            CloseHandle(token);
            return false;
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let ok = AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut());
        let err = GetLastError();
        CloseHandle(token);

        ok != 0 && err == 0
    }
}

/// Samples live system memory directly from kernel32 (`GlobalMemoryStatusEx`)
/// and ntdll (`NtQuerySystemInformation(SystemMemoryListInformation)`).
pub fn query_memory() -> MemorySnapshot {
    let mut stat: MEMORYSTATUSEX = unsafe { zeroed() };
    stat.dwLength = size_of::<MEMORYSTATUSEX>() as u32;

    let ok = unsafe { GlobalMemoryStatusEx(&mut stat) };
    if ok == 0 || stat.ullTotalPhys == 0 {
        return MemorySnapshot::default();
    }

    let total = stat.ullTotalPhys;
    let avail = stat.ullAvailPhys.min(total);
    let in_use = total.saturating_sub(avail);
    let used_percent = ((in_use as f64 / total as f64) * 100.0) as f32;

    if let Some((standby_raw, _free_raw, modified_raw)) = query_memory_lists() {
        let standby = standby_raw.min(avail);
        let free = avail.saturating_sub(standby);
        MemorySnapshot {
            total_bytes: total,
            in_use_bytes: in_use,
            standby_bytes: standby,
            free_bytes: free,
            modified_bytes: modified_raw,
            used_percent,
            standby_exact: true,
        }
    } else {
        MemorySnapshot {
            total_bytes: total,
            in_use_bytes: in_use,
            standby_bytes: 0,
            free_bytes: avail,
            modified_bytes: 0,
            used_percent,
            standby_exact: false,
        }
    }
}

fn query_memory_lists() -> Option<(u64, u64, u64)> {
    let query_fn = ntdll().query_system_information?;
    let page_size = system_page_size();

    let mut info: SystemMemoryListInformation = unsafe { zeroed() };
    let mut ret_len: u32 = 0;

    let status = unsafe {
        query_fn(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&mut info as *mut SystemMemoryListInformation).cast::<c_void>(),
            size_of::<SystemMemoryListInformation>() as u32,
            &mut ret_len,
        )
    };

    if status < STATUS_SUCCESS {
        return None;
    }

    let standby_pages: u64 = info.page_count_by_priority.iter().map(|&p| p as u64).sum();
    let free_pages: u64 = info.zero_page_count as u64 + info.free_page_count as u64;
    let modified_pages: u64 =
        info.modified_page_count as u64 + info.modified_no_write_page_count as u64;

    Some((
        standby_pages.saturating_mul(page_size),
        free_pages.saturating_mul(page_size),
        modified_pages.saturating_mul(page_size),
    ))
}

/// Executes one step of the 5-stage Kernel Purge Pipeline.
pub fn execute_purge_step(step: PurgeStep) -> Result<(), String> {
    match step {
        PurgeStep::EmptyWorkingSets => call_memory_list_command(MEMORY_EMPTY_WORKING_SETS),
        PurgeStep::EmptySystemWorkingSet => empty_system_working_set(),
        PurgeStep::EmptyModifiedPageList => call_memory_list_command(MEMORY_FLUSH_MODIFIED_LIST),
        PurgeStep::EmptyPriority0StandbyList => {
            call_memory_list_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST)
        }
        PurgeStep::EmptyStandbyList => call_memory_list_command(MEMORY_PURGE_STANDBY_LIST),
    }
}

fn call_memory_list_command(mut command: u32) -> Result<(), String> {
    let set_fn = ntdll()
        .set_system_information
        .ok_or_else(|| "ntdll!NtSetSystemInformation unavailable".to_string())?;

    let status = unsafe {
        set_fn(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&mut command as *mut u32).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
    };

    if status >= STATUS_SUCCESS {
        Ok(())
    } else {
        Err(format_ntstatus(status))
    }
}

fn empty_system_working_set() -> Result<(), String> {
    if let Some(set_fn) = ntdll().set_system_information {
        let mut info: SystemFileCacheInformation = unsafe { zeroed() };
        info.minimum_working_set = usize::MAX;
        info.maximum_working_set = usize::MAX;

        let status = unsafe {
            set_fn(
                SYSTEM_FILECACHE_INFORMATION,
                (&mut info as *mut SystemFileCacheInformation).cast::<c_void>(),
                size_of::<SystemFileCacheInformation>() as u32,
            )
        };

        if status >= STATUS_SUCCESS {
            return Ok(());
        }

        // Fallback to kernel32 SetSystemFileCacheSize.
        let ok = unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) };
        if ok != 0 {
            return Ok(());
        }

        return Err(format_ntstatus(status));
    }

    let ok = unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) };
    if ok != 0 {
        Ok(())
    } else {
        let err = unsafe { GetLastError() };
        Err(format!("Win32 error {err}"))
    }
}

/// Safe-Mode Auto-Clean pipeline: runs ONLY Step 4 (Priority 0 Standby List) and
/// Step 5 (Standby List). Never empties active Working Sets or Modified Page List,
/// preventing micro-stutters in games and active applications.
pub fn execute_safe_standby_clean() -> SafeCleanReport {
    let _ = enable_kernel_privileges();
    let before = query_memory();
    let start = std::time::Instant::now();

    let mut ok = 0usize;
    if execute_purge_step(PurgeStep::EmptyPriority0StandbyList).is_ok() {
        ok += 1;
    }
    if execute_purge_step(PurgeStep::EmptyStandbyList).is_ok() {
        ok += 1;
    }

    let elapsed_ms = start.elapsed().as_millis().max(1);
    let after = query_memory();
    let freed_standby_bytes = before.standby_bytes.saturating_sub(after.standby_bytes);

    SafeCleanReport {
        steps_ok: ok,
        freed_standby_bytes,
        elapsed_ms,
    }
}

/// Trims RAM X V2's own process working set to minimize resident footprint.
pub fn trim_self_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn format_ntstatus(status: i32) -> String {
    let code = status as u32;
    match code {
        0xC000_0061 => "Privilege not held (run as Admin)".to_string(),
        0xC000_0022 => "Access denied (Admin required)".to_string(),
        0xC000_0004 => "Struct size mismatch (0xC0000004)".to_string(),
        0xC000_0003 => "Invalid info class (0xC0000003)".to_string(),
        _ => format!("NTSTATUS 0x{code:08X}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_x64_kernel_struct_sizes_match_abi() {
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<SystemFileCacheInformation>(), 64);
            assert_eq!(size_of::<SystemMemoryListInformation>(), 176);
        }
    }

    #[test]
    fn live_memory_query_succeeds() {
        let _ = enable_kernel_privileges();
        let snap = query_memory();
        assert!(snap.total_bytes > 0, "Total physical memory must be > 0");
        assert!(snap.in_use_bytes <= snap.total_bytes);
        assert!(snap.used_percent >= 0.0 && snap.used_percent <= 100.0);
        assert_eq!(
            snap.in_use_bytes + snap.standby_bytes + snap.free_bytes,
            snap.total_bytes
        );
    }

    #[test]
    fn cpu_sampler_reads_valid_range() {
        let mut sampler = CpuSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let load = sampler.sample();
        assert!(
            (0.0..=100.0).contains(&load),
            "CPU load out of bounds: {load}"
        );
    }
}
