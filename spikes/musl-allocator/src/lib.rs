//! Shared by the spike's binaries (docs/spikes/musl-allocator.md): the
//! global allocator chosen by feature, and process statistics.
#![forbid(unsafe_code)]

#[cfg(feature = "alloc-mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "alloc-jemalloc")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(feature = "alloc-dlmalloc")]
#[global_allocator]
static GLOBAL: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

/// Name of the allocator compiled in, as reported in results.
pub fn allocator() -> &'static str {
    if cfg!(feature = "alloc-mimalloc") {
        "mimalloc"
    } else if cfg!(feature = "alloc-jemalloc") {
        "jemalloc"
    } else if cfg!(feature = "alloc-dlmalloc") {
        "dlmalloc"
    } else if cfg!(target_env = "musl") {
        "musl"
    } else {
        "glibc"
    }
}

/// CPU seconds (user, system) and resident memory (current, peak) in KiB,
/// read from /proc/self.
pub fn proc_stats() -> serde_json::Value {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // Fields after the parenthesised command name; utime and stime are the
    // 12th and 13th of those, in clock ticks (100 per second on Linux).
    let rest = stat.rsplit_once(')').map(|x| x.1).unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100.0;
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |key: &str| {
        status
            .lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
    };
    // TCP segments sent from this network namespace (the server's container
    // holds only the server): a check that deliveries are real network writes.
    let snmp = std::fs::read_to_string("/proc/net/snmp").unwrap_or_default();
    let tcp: Vec<&str> = snmp.lines().filter(|l| l.starts_with("Tcp:")).collect();
    let out_segs = match (tcp.first(), tcp.get(1)) {
        (Some(h), Some(v)) => h
            .split_whitespace()
            .zip(v.split_whitespace())
            .find(|(k, _)| *k == "OutSegs")
            .and_then(|(_, v)| v.parse::<u64>().ok())
            .unwrap_or(0),
        _ => 0,
    };
    serde_json::json!({
        "utime": tick(11), "stime": tick(12), "tcp_out_segs": out_segs,
        "rss_kib": kib("VmRSS:"), "hwm_kib": kib("VmHWM:"),
        "threads": kib("Threads:"),
    })
}

/// Wall-clock nanoseconds. Server and load generator share one kernel, so
/// their clocks agree; runs are seconds long.
pub fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}
