//! Global process-wide `EmbeddedEasyTierDriver` registry and C-ABI FFI hooks for
//! Android JNI (`VpnService`), HarmonyOS NAPI (`VpnExtensionAbility`), and iOS
//! (`NEPacketTunnelProvider`) TUN file-descriptor injection & socket protection.

use std::ffi::{CStr, c_char};
#[cfg(feature = "embedded-easytier")]
use std::sync::RwLock;
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Result, anyhow};
use uuid::Uuid;

#[cfg(feature = "embedded-easytier")]
use crate::config::NetworkConfig;
#[cfg(feature = "embedded-easytier")]
use crate::engine::EngineDriver;
use crate::engine::MobileTunConfig;
#[cfg(feature = "embedded-easytier")]
use crate::toml_codec::{generate_toml, parse_toml};

static LAST_FFI_ERROR: OnceLock<Mutex<String>> = OnceLock::new();

fn set_last_error(msg: impl Into<String>) {
    let lock = LAST_FFI_ERROR.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut guard) = lock.lock() {
        *guard = msg.into();
    }
}

fn clear_last_error() {
    set_last_error(String::new());
}

/// Shared background Tokio runtime used when synchronous C-ABI / JNI / NAPI callers invoke
/// async `EmbeddedEasyTierDriver` operations outside an active Tokio context.
#[cfg(feature = "embedded-easytier")]
fn ffi_tokio_runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("easytier-ffi")
            .enable_all()
            .build()
            .expect("failed to build EasyTier FFI tokio runtime")
    })
}

#[cfg(feature = "embedded-easytier")]
fn run_async_blocking<F, T>(fut: F) -> T
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        // Avoid `block_on` panic if invoked from inside an existing Tokio worker thread.
        std::thread::spawn(move || ffi_tokio_runtime().block_on(fut))
            .join()
            .expect("EasyTier FFI worker thread panicked")
    } else {
        ffi_tokio_runtime().block_on(fut)
    }
}

#[cfg(feature = "embedded-easytier")]
static GLOBAL_EMBEDDED_DRIVER: OnceLock<RwLock<Option<Arc<crate::EmbeddedEasyTierDriver>>>> =
    OnceLock::new();

/// Registers the active in-process [`crate::EmbeddedEasyTierDriver`] so platform native bridges
/// (Android JNI, HarmonyOS NAPI, iOS NetworkExtension) share the exact same EasyTier manager.
#[cfg(feature = "embedded-easytier")]
pub fn register_global_embedded_driver(driver: &Arc<crate::EmbeddedEasyTierDriver>) {
    let slot = GLOBAL_EMBEDDED_DRIVER.get_or_init(|| RwLock::new(None));
    if let Ok(mut guard) = slot.write() {
        *guard = Some(driver.clone());
    }
}

/// Returns the active [`crate::EmbeddedEasyTierDriver`], lazily initializing a standalone compact
/// instance if called inside a separate OS VPN Extension process before `AppStore` exists.
#[cfg(feature = "embedded-easytier")]
pub fn global_embedded_driver() -> Arc<crate::EmbeddedEasyTierDriver> {
    let slot = GLOBAL_EMBEDDED_DRIVER.get_or_init(|| RwLock::new(None));
    if let Ok(guard) = slot.read()
        && let Some(ref existing) = *guard
    {
        return existing.clone();
    }
    let mut guard = slot.write().unwrap_or_else(|e| e.into_inner());
    if let Some(ref existing) = *guard {
        return existing.clone();
    }
    let runtime_dir =
        std::env::temp_dir().join(format!("easytier-gui-ext-runtime-{}", std::process::id()));
    let compact_mobile = cfg!(any(
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
    ));
    let created = Arc::new(crate::EmbeddedEasyTierDriver::new(
        runtime_dir,
        "127.0.0.1:0".to_string(),
        None,
        compact_mobile,
    ));
    *guard = Some(created.clone());
    created
}

/// Attaches an OS VPN TUN file descriptor (`tun_fd`) to `instance_id` (or to all currently active
/// EasyTier instances when `instance_id` is `None`).
pub fn global_attach_tun_fd(instance_id: Option<Uuid>, tun_fd: i32) -> Result<()> {
    #[cfg(feature = "embedded-easytier")]
    {
        let driver = global_embedded_driver();
        run_async_blocking(async move {
            match instance_id {
                Some(id) => driver.attach_tun_fd(id, tun_fd).await,
                None => driver.attach_tun_fd_all(tun_fd).await,
            }
        })
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = (instance_id, tun_fd);
        anyhow::bail!("embedded-easytier feature is not enabled in this build")
    }
}

/// Starts or replaces a real in-process EasyTier instance from raw TOML + optional `tun_fd`.
pub fn global_start_instance(
    instance_id: Option<Uuid>,
    toml_text: &str,
    tun_fd: Option<i32>,
) -> Result<Uuid> {
    #[cfg(feature = "embedded-easytier")]
    {
        let (mut cfg, _) = parse_toml(toml_text)
            .or_else(|_| -> Result<(NetworkConfig, _)> {
                let mut blank = NetworkConfig::new_blank("vpn-ext");
                blank.raw_toml_source = Some(toml_text.to_string());
                Ok((blank, crate::config::ConfigPermission::Writable))
            })?;
        if let Some(explicit_id) = instance_id {
            cfg.instance_id = explicit_id;
        }
        let resolved_id = cfg.instance_id;
        let effective_toml = if toml_text.trim().is_empty() {
            generate_toml(&cfg, false)
        } else {
            toml_text.to_string()
        };
        let driver = global_embedded_driver();
        run_async_blocking(async move {
            driver
                .start_instance(&cfg, &effective_toml, tun_fd.filter(|&fd| fd > 0))
                .await
        })?;
        Ok(resolved_id)
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = (instance_id, toml_text, tun_fd);
        anyhow::bail!("embedded-easytier feature is not enabled in this build")
    }
}

/// Stops a running EasyTier instance by UUID (or stops all running instances if `None`).
pub fn global_stop_instance(instance_id: Option<Uuid>) -> Result<()> {
    #[cfg(feature = "embedded-easytier")]
    {
        let driver = global_embedded_driver();
        run_async_blocking(async move {
            if let Some(id) = instance_id {
                driver.stop_instance(id).await
            } else {
                for id in driver.list_running_instance_ids().await {
                    let _ = driver.stop_instance(id).await;
                }
                Ok(())
            }
        })
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = instance_id;
        anyhow::bail!("embedded-easytier feature is not enabled in this build")
    }
}

/// Computes the merged [`MobileTunConfig`] JSON (addresses, routes, DNS, MTU) for all running
/// instances (used by Android `VpnService.Builder` / HarmonyOS `VpnConfig` / iOS `NEPacketTunnel`).
pub fn global_get_mobile_tun_config_json(instance_id: Option<Uuid>) -> Result<String> {
    #[cfg(feature = "embedded-easytier")]
    {
        let driver = global_embedded_driver();
        let cfg: MobileTunConfig = run_async_blocking(async move {
            let ids = match instance_id {
                Some(id) => vec![id],
                None => Vec::new(),
            };
            driver.mobile_tun_config(&ids).await
        });
        Ok(serde_json::to_string(&cfg)?)
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = instance_id;
        Ok(serde_json::to_string(&MobileTunConfig::default())?)
    }
}

/// Collects and serializes [`crate::model::RunningInstanceInfo`] as UTF-8 JSON for `instance_id`
/// (or the first active instance when `instance_id` is `None`) from the global/extension
/// [`crate::EmbeddedEasyTierDriver`].
pub fn global_collect_info_json(instance_id: Option<Uuid>) -> Result<String> {
    #[cfg(feature = "embedded-easytier")]
    {
        let driver = global_embedded_driver();
        let info = run_async_blocking(async move {
            match instance_id {
                Some(id) => {
                    let mut map = driver.collect_info(&[id]).await?;
                    map.remove(&id)
                        .ok_or_else(|| anyhow!("EasyTier instance {id} is not running"))
                }
                None => {
                    let map = driver.collect_info(&[]).await?;
                    map.into_values()
                        .next()
                        .ok_or_else(|| anyhow!("no running EasyTier instance found"))
                }
            }
        })?;
        Ok(serde_json::to_string(&info)?)
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = instance_id;
        anyhow::bail!("embedded-easytier feature is not enabled in this build")
    }
}

/// Callback type invoked synchronously before outbound EasyTier sockets bind/connect so OS VPN
/// hosts (`Android VpnService.protect`, `HarmonyOS VpnConnection.protect`) can bypass TUN loops.
pub type SocketProtectorFn = Arc<dyn Fn(i32) -> Result<(), String> + Send + Sync + 'static>;

/// Installs a process-wide socket protection callback (`Android VpnService.protect(fd)` /
/// `HarmonyOS VpnConnection.protect(fd)`) into upstream EasyTier's `socket_protector`.
pub fn install_socket_protector_fn(callback: Option<SocketProtectorFn>) {
    #[cfg(feature = "embedded-easytier")]
    {
        struct FnSocketProtector {
            cb: SocketProtectorFn,
        }

        #[async_trait::async_trait]
        impl easytier::socket_protector::NativeSocketProtector for FnSocketProtector {
            async fn protect(&self, socket_handle: u64) -> std::io::Result<()> {
                let fd = i32::try_from(socket_handle).map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("socket handle {socket_handle} out of i32 range"),
                    )
                })?;
                (self.cb)(fd).map_err(std::io::Error::other)
            }
        }

        let protector = callback.map(|cb| {
            Arc::new(FnSocketProtector { cb })
                as Arc<dyn easytier::socket_protector::NativeSocketProtector>
        });
        easytier::socket_protector::set_native_socket_protector(protector);
    }
    #[cfg(not(feature = "embedded-easytier"))]
    {
        let _ = callback;
    }
}

unsafe fn parse_optional_uuid_cstr(ptr: *const c_char) -> Result<Option<Uuid>> {
    if ptr.is_null() {
        return Ok(None);
    }
    // SAFETY: Caller guarantees `ptr` is either null or a NUL-terminated C string.
    let raw = unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map_err(|e| anyhow!("invalid UTF-8 UUID string: {e}"))?
        .trim();
    if raw.is_empty() || raw == "*" {
        return Ok(None);
    }
    let id = Uuid::parse_str(raw).map_err(|e| anyhow!("invalid instance UUID '{raw}': {e}"))?;
    Ok(Some(id))
}

// ============================================================================
// Exported C-ABI Functions (Android JNI / HarmonyOS NAPI / iOS Swift-C Bridge)
// ============================================================================

/// Attaches an OS VPN TUN file descriptor (`tun_fd`) directly to the in-process EasyTier `v2.7.2`
/// `EmbeddedEasyTierDriver` (`NativeInstanceManager`).
///
/// - `instance_uuid_cstr`: NUL-terminated UUID string (or NULL / `""` to attach to all active
///   TUN-enabled EasyTier instances).
/// - `tun_fd`: OS TUN file descriptor (`> 0` to attach/replace, `<= 0` to detach).
/// - Returns `0` on success, `-1` on invalid arguments, `-2` on runtime error (inspectable via
///   [`easytier_gui_last_error`]).
///
/// # Safety
/// `instance_uuid_cstr` must be either NULL or a valid NUL-terminated C string pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_attach_tun_fd(
    instance_uuid_cstr: *const c_char,
    tun_fd: i32,
) -> i32 {
    let parsed_id = match unsafe { parse_optional_uuid_cstr(instance_uuid_cstr) } {
        Ok(id) => id,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };
    match global_attach_tun_fd(parsed_id, tun_fd) {
        Ok(()) => {
            clear_last_error();
            0
        }
        Err(err) => {
            set_last_error(format!("{err:#}"));
            -2
        }
    }
}

/// Starts or restarts a real EasyTier `v2.7.2` instance from TOML and optional `tun_fd`.
///
/// Returns `0` on success, `< 0` on failure.
///
/// # Safety
/// `instance_uuid_cstr` may be NULL or a valid NUL-terminated C string; `toml_cstr` must be a
/// non-NULL NUL-terminated UTF-8 TOML string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_start_instance(
    instance_uuid_cstr: *const c_char,
    toml_cstr: *const c_char,
    tun_fd: i32,
) -> i32 {
    if toml_cstr.is_null() {
        set_last_error("toml_cstr cannot be NULL");
        return -1;
    }
    let parsed_id = match unsafe { parse_optional_uuid_cstr(instance_uuid_cstr) } {
        Ok(id) => id,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };
    // SAFETY: Checked non-null above; caller guarantees NUL-terminated string.
    let toml_str = match unsafe { CStr::from_ptr(toml_cstr) }.to_str() {
        Ok(s) => s,
        Err(err) => {
            set_last_error(format!("invalid UTF-8 TOML: {err}"));
            return -1;
        }
    };
    match global_start_instance(parsed_id, toml_str, (tun_fd > 0).then_some(tun_fd)) {
        Ok(_) => {
            clear_last_error();
            0
        }
        Err(err) => {
            set_last_error(format!("{err:#}"));
            -2
        }
    }
}

/// Stops a running EasyTier `v2.7.2` instance by UUID (or all instances when NULL/`""`).
///
/// # Safety
/// `instance_uuid_cstr` must be either NULL or a valid NUL-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_stop_instance(instance_uuid_cstr: *const c_char) -> i32 {
    let parsed_id = match unsafe { parse_optional_uuid_cstr(instance_uuid_cstr) } {
        Ok(id) => id,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };
    match global_stop_instance(parsed_id) {
        Ok(()) => {
            clear_last_error();
            0
        }
        Err(err) => {
            set_last_error(format!("{err:#}"));
            -2
        }
    }
}

/// Registers (or clears when `None`) a C-ABI outbound socket protector callback (`0` = protected,
/// non-zero = error) so Android `VpnService.protect(fd)` and HarmonyOS `VpnConnection.protect(fd)`
/// prevent VPN routing loops.
#[unsafe(no_mangle)]
pub extern "C" fn easytier_gui_register_socket_protector(
    cb: Option<extern "C" fn(fd: i32) -> i32>,
) -> i32 {
    match cb {
        Some(func) => {
            install_socket_protector_fn(Some(Arc::new(move |fd: i32| {
                let rc = func(fd);
                if rc == 0 {
                    Ok(())
                } else {
                    Err(format!("native socket protector returned code {rc} for fd={fd}"))
                }
            })));
        }
        None => install_socket_protector_fn(None),
    }
    clear_last_error();
    0
}

unsafe fn write_utf8_c_buffer(bytes: &[u8], out_buf: *mut c_char, out_cap: usize) -> i32 {
    if !out_buf.is_null() && out_cap > 0 {
        let copy_len = bytes.len().min(out_cap - 1);
        // SAFETY: Caller guarantees `out_buf` points to at least `out_cap` writable bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf.cast::<u8>(), copy_len);
            *out_buf.add(copy_len) = 0;
        }
    }
    i32::try_from(bytes.len()).unwrap_or(i32::MAX)
}

/// Serializes [`crate::model::RunningInstanceInfo`] JSON for `instance_uuid_cstr` (or the active
/// single-tunnel instance when NULL/`""`/`"*"`) from the process-local `EmbeddedEasyTierDriver`
/// into `out_buf` (NUL-terminated when `out_cap > 0`).
///
/// - Returns the full UTF-8 JSON byte length (excluding NUL, `>= 0`) on success. If the returned
///   length is `>= out_cap`, the output was truncated and callers may retry with `ret + 1` bytes.
/// - Returns `-1` on invalid UUID string, `-2` when not running or on runtime error (inspectable
///   via [`easytier_gui_last_error`]).
///
/// # Safety
/// `instance_uuid_cstr` must be NULL or a valid NUL-terminated C string. If `out_buf` is non-NULL
/// and `out_cap > 0`, `out_buf` must point to at least `out_cap` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_collect_info_json(
    instance_uuid_cstr: *const c_char,
    out_buf: *mut c_char,
    out_cap: usize,
) -> i32 {
    let parsed_id = match unsafe { parse_optional_uuid_cstr(instance_uuid_cstr) } {
        Ok(id) => id,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };
    match global_collect_info_json(parsed_id) {
        Ok(json) => {
            clear_last_error();
            unsafe { write_utf8_c_buffer(json.as_bytes(), out_buf, out_cap) }
        }
        Err(err) => {
            set_last_error(format!("{err:#}"));
            -2
        }
    }
}

/// Serializes [`MobileTunConfig`] JSON (`ipv4_addr`, `ipv6_addr`, `mtu`, `routes`, `dns_servers`)
/// for `instance_uuid_cstr` (or all running instances when NULL/`""`) into `out_buf`.
///
/// Returns UTF-8 byte length (`>= 0`) on success, `< 0` on error.
///
/// # Safety
/// `instance_uuid_cstr` must be NULL or a valid NUL-terminated C string. If `out_buf` is non-NULL
/// and `out_cap > 0`, `out_buf` must point to at least `out_cap` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_get_mobile_tun_config_json(
    instance_uuid_cstr: *const c_char,
    out_buf: *mut c_char,
    out_cap: usize,
) -> i32 {
    let parsed_id = match unsafe { parse_optional_uuid_cstr(instance_uuid_cstr) } {
        Ok(id) => id,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };
    match global_get_mobile_tun_config_json(parsed_id) {
        Ok(json) => {
            clear_last_error();
            unsafe { write_utf8_c_buffer(json.as_bytes(), out_buf, out_cap) }
        }
        Err(err) => {
            set_last_error(format!("{err:#}"));
            -2
        }
    }
}

/// Copies the last FFI error string (UTF-8, NUL-terminated) into `buf` (up to `buf_len` bytes)
/// and returns the full byte length of the error message (excluding NUL).
///
/// # Safety
/// If `buf` is non-NULL and `buf_len > 0`, `buf` must point to at least `buf_len` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn easytier_gui_last_error(buf: *mut c_char, buf_len: usize) -> usize {
    let msg = LAST_FFI_ERROR
        .get()
        .and_then(|m| m.lock().ok().map(|g| g.clone()))
        .unwrap_or_default();
    let bytes = msg.as_bytes();
    if !buf.is_null() && buf_len > 0 {
        let copy_len = bytes.len().min(buf_len - 1);
        // SAFETY: `buf` is valid for `buf_len` bytes and `copy_len < buf_len`.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.cast::<u8>(), copy_len);
            *buf.add(copy_len) = 0;
        }
    }
    bytes.len()
}

/// Forces `cdylib` linkers on Android and HarmonyOS to retain all exported C-ABI symbols.
#[inline(never)]
pub fn exported_ffi_symbol_table() -> [usize; 7] {
    [
        easytier_gui_attach_tun_fd as *const () as usize,
        easytier_gui_start_instance as *const () as usize,
        easytier_gui_stop_instance as *const () as usize,
        easytier_gui_collect_info_json as *const () as usize,
        easytier_gui_get_mobile_tun_config_json as *const () as usize,
        easytier_gui_register_socket_protector as *const () as usize,
        easytier_gui_last_error as *const () as usize,
    ]
}

#[cfg(all(test, feature = "embedded-easytier"))]
mod tests {
    use std::ffi::CString;

    use super::*;
    use crate::config::DhcpMode;
    use crate::model::RunningInstanceInfo;

    #[test]
    fn ffi_standalone_start_collect_info_json_and_stop_roundtrip() {
        let mut cfg = NetworkConfig::new_blank("ffi-ext-test");
        cfg.dhcp = DhcpMode::Disabled;
        cfg.ipv4 = Some("10.199.99.1/24".to_string());
        cfg.hostname = Some("ohos-vpn-ext".to_string());
        cfg.flags.enable_tun = false;
        cfg.flags.use_smoltcp = true;
        cfg.listeners = Some(Vec::new());
        let id = cfg.instance_id;
        let uuid_c = CString::new(id.to_string()).unwrap();
        let toml_c = CString::new(generate_toml(&cfg, false)).unwrap();

        let start_rc =
            unsafe { easytier_gui_start_instance(uuid_c.as_ptr(), toml_c.as_ptr(), -1) };
        assert_eq!(start_rc, 0, "standalone FFI start_instance must succeed");

        // Size-probe call (`NULL, 0`) returns positive byte length, then generous buffer read parses JSON.
        let needed =
            unsafe { easytier_gui_collect_info_json(uuid_c.as_ptr(), std::ptr::null_mut(), 0) };
        assert!(needed > 20, "expected positive JSON length, got {needed}");

        let mut buf = vec![0 as c_char; 65_536];
        let mut written =
            unsafe { easytier_gui_collect_info_json(uuid_c.as_ptr(), buf.as_mut_ptr(), buf.len()) };
        if written > 0 && (written as usize) >= buf.len() {
            buf.resize((written as usize) + 4096, 0);
            written = unsafe {
                easytier_gui_collect_info_json(uuid_c.as_ptr(), buf.as_mut_ptr(), buf.len())
            };
        }
        assert!(written > 20 && (written as usize) < buf.len());
        let raw_json = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap();
        let parsed: RunningInstanceInfo =
            serde_json::from_str(raw_json).expect("valid RunningInstanceInfo JSON");
        assert_eq!(parsed.instance_id, id);
        assert_eq!(parsed.node_info.hostname, "ohos-vpn-ext");
        assert_eq!(
            parsed.node_info.virtual_ipv4.as_deref(),
            Some("10.199.99.1/24")
        );

        let mut tun_buf = vec![0 as c_char; 1024];
        let tun_len = unsafe {
            easytier_gui_get_mobile_tun_config_json(
                uuid_c.as_ptr(),
                tun_buf.as_mut_ptr(),
                tun_buf.len(),
            )
        };
        assert!(tun_len > 10);

        let stop_rc = unsafe { easytier_gui_stop_instance(uuid_c.as_ptr()) };
        assert_eq!(stop_rc, 0);

        // After stop, `collect_info_json` returns `-2`.
        let after_stop =
            unsafe { easytier_gui_collect_info_json(uuid_c.as_ptr(), buf.as_mut_ptr(), buf.len()) };
        assert_eq!(after_stop, -2);
    }
}
