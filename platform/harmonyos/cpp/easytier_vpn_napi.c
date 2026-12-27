/*
 * HarmonyOS N-API C11 shim (`libeasytier_vpn_napi.so`) for `EasyTierVpnExtensionAbility`.
 *
 * Why this exists:
 * - On HarmonyOS, `EasyTierVpnExtensionAbility` runs in a separate `:vpn` OS process
 *   (`com.eazytier.eazytier:vpn`), isolated from `EntryAbility`.
 * - `VpnConnection.create()` returns a kernel `tunFd` and `protectProcessNet()` / `protect(fd)`
 *   only protect sockets inside that `:vpn` process.
 * - This tiny pure-C11 N-API module dynamically loads `libnsh_platform_harmonyos.so` via
 *   `dlopen("libnsh_platform_harmonyos.so", RTLD_NOW | RTLD_GLOBAL)` + `dlsym` and exposes
 *   async, deadlock-free JS bindings to the exported `easytier_gui_*` C-ABI functions from
 *   `crates/easytier-gui-core/src/ffi.rs` so real upstream EasyTier v2.7.2 runs directly
 *   inside `:vpn`.
 *
 * Pure C11 + POSIX pthread + OHOS NDK (`libace_napi.z.so`, `libhilog_ndk.z.so`, `libc.so`):
 * requires zero `libc++_shared.so` deployment.
 */

#define _POSIX_C_SOURCE 200809L

#include <dlfcn.h>
#include <errno.h>
#include <hilog/log.h>
#include <napi/native_api.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define ET_LOG_DOMAIN 0x9527
#define ET_LOG_TAG "EasyTierVpnNapi"

#define LOGI(fmt, ...) OH_LOG_Print(LOG_APP, LOG_INFO, ET_LOG_DOMAIN, ET_LOG_TAG, fmt, ##__VA_ARGS__)
#define LOGW(fmt, ...) OH_LOG_Print(LOG_APP, LOG_WARN, ET_LOG_DOMAIN, ET_LOG_TAG, fmt, ##__VA_ARGS__)
#define LOGE(fmt, ...) OH_LOG_Print(LOG_APP, LOG_ERROR, ET_LOG_DOMAIN, ET_LOG_TAG, fmt, ##__VA_ARGS__)

/* ============================================================================
 * Dynamic FFI table resolved from `libnsh_platform_harmonyos.so`
 * ============================================================================ */

typedef int32_t (*fn_start_instance_t)(const char *uuid, const char *toml, int32_t tun_fd);
typedef int32_t (*fn_stop_instance_t)(const char *uuid);
typedef int32_t (*fn_attach_tun_fd_t)(const char *uuid, int32_t tun_fd);
typedef int32_t (*fn_collect_info_json_t)(const char *uuid, char *out_buf, size_t out_cap);
typedef int32_t (*fn_get_mobile_tun_config_json_t)(const char *uuid, char *out_buf, size_t out_cap);
typedef int32_t (*fn_socket_protector_cb_t)(int32_t fd);
typedef int32_t (*fn_register_socket_protector_t)(fn_socket_protector_cb_t cb);
typedef size_t (*fn_last_error_t)(char *buf, size_t buf_len);

static pthread_mutex_t g_dl_mu = PTHREAD_MUTEX_INITIALIZER;
static void *g_core_handle = NULL;
static bool g_core_loaded = false;
static char g_dl_error[512] = {0};

static fn_start_instance_t g_fn_start_instance = NULL;
static fn_stop_instance_t g_fn_stop_instance = NULL;
static fn_attach_tun_fd_t g_fn_attach_tun_fd = NULL;
static fn_collect_info_json_t g_fn_collect_info_json = NULL;
static fn_get_mobile_tun_config_json_t g_fn_get_mobile_tun_config_json = NULL;
static fn_register_socket_protector_t g_fn_register_socket_protector = NULL;
static fn_last_error_t g_fn_last_error = NULL;

static void set_dl_error(const char *msg) {
    if (msg == NULL) {
        g_dl_error[0] = '\0';
        return;
    }
    snprintf(g_dl_error, sizeof(g_dl_error), "%s", msg);
}

static bool ensure_core_loaded(void) {
    pthread_mutex_lock(&g_dl_mu);
    if (g_core_loaded) {
        pthread_mutex_unlock(&g_dl_mu);
        return true;
    }

    const char *candidates[] = {
        "libnsh_platform_harmonyos.so",
        "/data/storage/el1/bundle/libs/arm64/libnsh_platform_harmonyos.so",
        NULL
    };

    void *handle = NULL;
    const char *last_err = "unknown dlopen error";
    for (size_t i = 0; i < sizeof(candidates) / sizeof(candidates[0]); ++i) {
        dlerror();
        handle = dlopen(candidates[i], RTLD_NOW | RTLD_GLOBAL);
        if (handle != NULL) {
            fn_start_instance_t probe = (fn_start_instance_t)dlsym(handle, "easytier_gui_start_instance");
            if (probe != NULL) {
                LOGI("Loaded EasyTier core symbols from %{public}s",
                     candidates[i] ? candidates[i] : "<process>");
                break;
            }
            if (candidates[i] != NULL) {
                dlclose(handle);
            }
            handle = NULL;
            last_err = "easytier_gui_start_instance symbol missing";
        } else {
            const char *e = dlerror();
            if (e != NULL) {
                last_err = e;
            }
            LOGW("dlopen(%{public}s) failed: %{public}s",
                 candidates[i] ? candidates[i] : "<process>", last_err);
        }
    }

    if (handle == NULL) {
        set_dl_error(last_err);
        LOGE("Failed to load libnsh_platform_harmonyos.so: %{public}s", g_dl_error);
        pthread_mutex_unlock(&g_dl_mu);
        return false;
    }

    g_core_handle = handle;
    g_fn_start_instance = (fn_start_instance_t)dlsym(handle, "easytier_gui_start_instance");
    g_fn_stop_instance = (fn_stop_instance_t)dlsym(handle, "easytier_gui_stop_instance");
    g_fn_attach_tun_fd = (fn_attach_tun_fd_t)dlsym(handle, "easytier_gui_attach_tun_fd");
    g_fn_collect_info_json = (fn_collect_info_json_t)dlsym(handle, "easytier_gui_collect_info_json");
    g_fn_get_mobile_tun_config_json =
        (fn_get_mobile_tun_config_json_t)dlsym(handle, "easytier_gui_get_mobile_tun_config_json");
    g_fn_register_socket_protector =
        (fn_register_socket_protector_t)dlsym(handle, "easytier_gui_register_socket_protector");
    g_fn_last_error = (fn_last_error_t)dlsym(handle, "easytier_gui_last_error");

    if (!g_fn_start_instance || !g_fn_stop_instance || !g_fn_attach_tun_fd ||
        !g_fn_register_socket_protector || !g_fn_last_error) {
        set_dl_error("required easytier_gui_* C-ABI symbols missing from libnsh_platform_harmonyos.so");
        LOGE("%{public}s", g_dl_error);
        pthread_mutex_unlock(&g_dl_mu);
        return false;
    }

    g_core_loaded = true;
    set_dl_error(NULL);
    LOGI("Resolved EasyTier C-ABI symbols (collect_info_json=%{public}d)",
         g_fn_collect_info_json != NULL ? 1 : 0);
    pthread_mutex_unlock(&g_dl_mu);
    return true;
}

static void copy_last_error(char *out, size_t cap) {
    if (out == NULL || cap == 0) {
        return;
    }
    out[0] = '\0';
    if (g_fn_last_error != NULL) {
        g_fn_last_error(out, cap);
    }
    if (out[0] == '\0' && g_dl_error[0] != '\0') {
        snprintf(out, cap, "%s", g_dl_error);
    }
}

/* ============================================================================
 * Helpers for JS UTF-8 string extraction & Error creation
 * ============================================================================ */

static char *dup_napi_string(napi_env env, napi_value val) {
    napi_valuetype vtype = napi_undefined;
    if (napi_typeof(env, val, &vtype) != napi_ok || vtype != napi_string) {
        return NULL;
    }
    size_t len = 0;
    if (napi_get_value_string_utf8(env, val, NULL, 0, &len) != napi_ok) {
        return NULL;
    }
    char *buf = (char *)malloc(len + 1);
    if (buf == NULL) {
        return NULL;
    }
    size_t written = 0;
    if (napi_get_value_string_utf8(env, val, buf, len + 1, &written) != napi_ok) {
        free(buf);
        return NULL;
    }
    buf[written] = '\0';
    return buf;
}

static napi_value make_js_error(napi_env env, const char *msg) {
    napi_value msg_val = NULL;
    napi_value err_val = NULL;
    const char *safe = (msg != NULL && msg[0] != '\0') ? msg : "EasyTier native call failed";
    napi_create_string_utf8(env, safe, NAPI_AUTO_LENGTH, &msg_val);
    napi_create_error(env, NULL, msg_val, &err_val);
    return err_val;
}

/* ============================================================================
 * Thread-safe, refcounted per-socket `VpnConnection.protect(fd)` trampoline
 * ============================================================================ */

static pthread_mutex_t g_protect_mu = PTHREAD_MUTEX_INITIALIZER;
static napi_threadsafe_function g_protect_tsfn = NULL;

typedef struct ProtectRequest {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    int32_t fd;
    int done;
    int32_t rc;
    int refcount;
} ProtectRequest;

static void protect_request_release(ProtectRequest *req) {
    if (req == NULL) {
        return;
    }
    pthread_mutex_lock(&req->mu);
    req->refcount -= 1;
    bool destroy = (req->refcount <= 0);
    pthread_mutex_unlock(&req->mu);
    if (destroy) {
        pthread_cond_destroy(&req->cv);
        pthread_mutex_destroy(&req->mu);
        free(req);
    }
}

static void protect_request_finish(ProtectRequest *req, int32_t rc) {
    if (req == NULL) {
        return;
    }
    pthread_mutex_lock(&req->mu);
    if (!req->done) {
        req->rc = rc;
        req->done = 1;
        pthread_cond_signal(&req->cv);
    }
    pthread_mutex_unlock(&req->mu);
    protect_request_release(req);
}

static napi_value protect_promise_on_resolve(napi_env env, napi_callback_info info) {
    void *data = NULL;
    napi_get_cb_info(env, info, NULL, NULL, NULL, &data);
    protect_request_finish((ProtectRequest *)data, 0);
    napi_value undef = NULL;
    napi_get_undefined(env, &undef);
    return undef;
}

static napi_value protect_promise_on_reject(napi_env env, napi_callback_info info) {
    void *data = NULL;
    napi_get_cb_info(env, info, NULL, NULL, NULL, &data);
    ProtectRequest *req = (ProtectRequest *)data;
    LOGW("JS protect(fd=%{public}d) Promise rejected", req ? req->fd : -1);
    protect_request_finish(req, -4);
    napi_value undef = NULL;
    napi_get_undefined(env, &undef);
    return undef;
}

static void call_js_protect(napi_env env, napi_value js_cb, void *context, void *data) {
    (void)context;
    ProtectRequest *req = (ProtectRequest *)data;
    if (req == NULL) {
        return;
    }
    if (env == NULL || js_cb == NULL) {
        protect_request_finish(req, -2);
        return;
    }

    napi_value undef = NULL;
    napi_value arg_fd = NULL;
    napi_value ret = NULL;
    napi_get_undefined(env, &undef);
    napi_create_int32(env, req->fd, &arg_fd);

    napi_status st = napi_call_function(env, undef, js_cb, 1, &arg_fd, &ret);
    bool has_exc = false;
    napi_is_exception_pending(env, &has_exc);
    if (st != napi_ok || has_exc) {
        if (has_exc) {
            napi_value exc = NULL;
            napi_get_and_clear_last_exception(env, &exc);
        }
        LOGW("JS protect(fd=%{public}d) threw synchronously", req->fd);
        protect_request_finish(req, -3);
        return;
    }

    bool is_promise = false;
    if (ret != NULL && napi_is_promise(env, ret, &is_promise) == napi_ok && is_promise) {
        napi_value then_fn = NULL;
        if (napi_get_named_property(env, ret, "then", &then_fn) == napi_ok) {
            napi_value on_resolve = NULL;
            napi_value on_reject = NULL;
            napi_create_function(env, "onProtectResolve", NAPI_AUTO_LENGTH,
                                 protect_promise_on_resolve, req, &on_resolve);
            napi_create_function(env, "onProtectReject", NAPI_AUTO_LENGTH,
                                 protect_promise_on_reject, req, &on_reject);
            napi_value then_args[2] = {on_resolve, on_reject};
            napi_value ignored = NULL;
            if (napi_call_function(env, ret, then_fn, 2, then_args, &ignored) == napi_ok) {
                /* Ownership of JS-side refcount transfers to on_resolve / on_reject. */
                return;
            }
            napi_is_exception_pending(env, &has_exc);
            if (has_exc) {
                napi_value exc = NULL;
                napi_get_and_clear_last_exception(env, &exc);
            }
        }
        protect_request_finish(req, -5);
        return;
    }

    /* Synchronous protect callback succeeded immediately. */
    protect_request_finish(req, 0);
}

static int32_t native_protect_trampoline(int32_t fd) {
    if (fd < 0) {
        return -1;
    }

    pthread_mutex_lock(&g_protect_mu);
    napi_threadsafe_function tsfn = g_protect_tsfn;
    if (tsfn != NULL) {
        if (napi_acquire_threadsafe_function(tsfn) != napi_ok) {
            tsfn = NULL;
        }
    }
    pthread_mutex_unlock(&g_protect_mu);

    if (tsfn == NULL) {
        return -1;
    }

    ProtectRequest *req = (ProtectRequest *)calloc(1, sizeof(ProtectRequest));
    if (req == NULL) {
        napi_release_threadsafe_function(tsfn, napi_tsfn_release);
        return -1;
    }
    pthread_mutex_init(&req->mu, NULL);
    pthread_cond_init(&req->cv, NULL);
    req->fd = fd;
    req->done = 0;
    req->rc = -1;
    req->refcount = 2; /* 1 for this waiting thread, 1 for call_js_protect */

    napi_status st = napi_call_threadsafe_function(tsfn, req, napi_tsfn_blocking);
    napi_release_threadsafe_function(tsfn, napi_tsfn_release);
    if (st != napi_ok) {
        protect_request_release(req); /* drop JS ref */
        protect_request_release(req); /* drop caller ref */
        return -1;
    }

    struct timespec deadline;
    clock_gettime(CLOCK_REALTIME, &deadline);
    deadline.tv_sec += 5;

    pthread_mutex_lock(&req->mu);
    while (!req->done) {
        int wait_rc = pthread_cond_timedwait(&req->cv, &req->mu, &deadline);
        if (wait_rc == ETIMEDOUT) {
            req->rc = -6;
            req->done = 1;
            LOGW("protect(fd=%{public}d) timed out after 5s", fd);
            break;
        }
    }
    int32_t result = req->rc;
    pthread_mutex_unlock(&req->mu);

    protect_request_release(req);
    return result;
}

static void clear_protect_internal(void) {
    if (g_fn_register_socket_protector != NULL) {
        g_fn_register_socket_protector(NULL);
    }
    pthread_mutex_lock(&g_protect_mu);
    napi_threadsafe_function tsfn = g_protect_tsfn;
    g_protect_tsfn = NULL;
    pthread_mutex_unlock(&g_protect_mu);
    if (tsfn != NULL) {
        napi_release_threadsafe_function(tsfn, napi_tsfn_abort);
    }
}

/* ============================================================================
 * Async Work: startInstance(id, toml, tunFd?) -> Promise<boolean>
 * ============================================================================ */

typedef struct StartWorkData {
    napi_async_work work;
    napi_deferred deferred;
    char *instance_id;
    char *toml;
    int32_t tun_fd;
    int32_t rc;
    char err_msg[512];
} StartWorkData;

static void start_execute(napi_env env, void *raw) {
    (void)env;
    StartWorkData *d = (StartWorkData *)raw;
    if (!ensure_core_loaded()) {
        d->rc = -100;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
        return;
    }
    d->rc = g_fn_start_instance(d->instance_id, d->toml, d->tun_fd);
    if (d->rc != 0) {
        copy_last_error(d->err_msg, sizeof(d->err_msg));
    }
}

static void start_complete(napi_env env, napi_status status, void *raw) {
    StartWorkData *d = (StartWorkData *)raw;
    if (status == napi_ok && d->rc == 0) {
        napi_value ok = NULL;
        napi_get_boolean(env, true, &ok);
        napi_resolve_deferred(env, d->deferred, ok);
    } else {
        napi_reject_deferred(env, d->deferred, make_js_error(env, d->err_msg));
    }
    napi_delete_async_work(env, d->work);
    free(d->instance_id);
    free(d->toml);
    free(d);
}

static napi_value js_start_instance(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value argv[3] = {NULL, NULL, NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);
    if (argc < 2) {
        napi_throw_type_error(env, NULL, "startInstance(instanceId, tomlConfig, tunFd?) requires >= 2 args");
        return NULL;
    }

    char *id = dup_napi_string(env, argv[0]);
    char *toml = dup_napi_string(env, argv[1]);
    if (id == NULL || toml == NULL) {
        free(id);
        free(toml);
        napi_throw_type_error(env, NULL, "instanceId and tomlConfig must be strings");
        return NULL;
    }

    int32_t tun_fd = -1;
    if (argc >= 3 && argv[2] != NULL) {
        napi_valuetype t = napi_undefined;
        if (napi_typeof(env, argv[2], &t) == napi_ok && t == napi_number) {
            napi_get_value_int32(env, argv[2], &tun_fd);
        }
    }

    StartWorkData *d = (StartWorkData *)calloc(1, sizeof(StartWorkData));
    if (d == NULL) {
        free(id);
        free(toml);
        napi_throw_error(env, NULL, "out of memory");
        return NULL;
    }
    d->instance_id = id;
    d->toml = toml;
    d->tun_fd = tun_fd;

    napi_value promise = NULL;
    napi_create_promise(env, &d->deferred, &promise);

    napi_value work_name = NULL;
    napi_create_string_utf8(env, "EasyTierStartInstance", NAPI_AUTO_LENGTH, &work_name);
    napi_create_async_work(env, NULL, work_name, start_execute, start_complete, d, &d->work);
    napi_queue_async_work(env, d->work);
    return promise;
}

/* ============================================================================
 * Async Work: stopInstance(id) -> Promise<boolean>
 * ============================================================================ */

typedef struct StopWorkData {
    napi_async_work work;
    napi_deferred deferred;
    char *instance_id;
    int32_t rc;
    char err_msg[512];
} StopWorkData;

static void stop_execute(napi_env env, void *raw) {
    (void)env;
    StopWorkData *d = (StopWorkData *)raw;
    if (!ensure_core_loaded()) {
        d->rc = -100;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
        return;
    }
    d->rc = g_fn_stop_instance(d->instance_id);
    if (d->rc != 0) {
        copy_last_error(d->err_msg, sizeof(d->err_msg));
    }
}

static void stop_complete(napi_env env, napi_status status, void *raw) {
    StopWorkData *d = (StopWorkData *)raw;
    if (status == napi_ok && d->rc == 0) {
        napi_value ok = NULL;
        napi_get_boolean(env, true, &ok);
        napi_resolve_deferred(env, d->deferred, ok);
    } else {
        napi_reject_deferred(env, d->deferred, make_js_error(env, d->err_msg));
    }
    napi_delete_async_work(env, d->work);
    free(d->instance_id);
    free(d);
}

static napi_value js_stop_instance(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value argv[1] = {NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);

    char *id = (argc >= 1 && argv[0] != NULL) ? dup_napi_string(env, argv[0]) : strdup("");
    if (id == NULL) {
        id = strdup("");
    }

    StopWorkData *d = (StopWorkData *)calloc(1, sizeof(StopWorkData));
    if (d == NULL) {
        free(id);
        napi_throw_error(env, NULL, "out of memory");
        return NULL;
    }
    d->instance_id = id;

    napi_value promise = NULL;
    napi_create_promise(env, &d->deferred, &promise);

    napi_value work_name = NULL;
    napi_create_string_utf8(env, "EasyTierStopInstance", NAPI_AUTO_LENGTH, &work_name);
    napi_create_async_work(env, NULL, work_name, stop_execute, stop_complete, d, &d->work);
    napi_queue_async_work(env, d->work);
    return promise;
}

/* ============================================================================
 * Async Work: attachTunFd(id, tunFd) -> Promise<boolean>
 * ============================================================================ */

typedef struct AttachWorkData {
    napi_async_work work;
    napi_deferred deferred;
    char *instance_id;
    int32_t tun_fd;
    int32_t rc;
    char err_msg[512];
} AttachWorkData;

static void attach_execute(napi_env env, void *raw) {
    (void)env;
    AttachWorkData *d = (AttachWorkData *)raw;
    if (!ensure_core_loaded()) {
        d->rc = -100;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
        return;
    }
    d->rc = g_fn_attach_tun_fd(d->instance_id, d->tun_fd);
    if (d->rc != 0) {
        copy_last_error(d->err_msg, sizeof(d->err_msg));
    }
}

static void attach_complete(napi_env env, napi_status status, void *raw) {
    AttachWorkData *d = (AttachWorkData *)raw;
    if (status == napi_ok && d->rc == 0) {
        napi_value ok = NULL;
        napi_get_boolean(env, true, &ok);
        napi_resolve_deferred(env, d->deferred, ok);
    } else {
        napi_reject_deferred(env, d->deferred, make_js_error(env, d->err_msg));
    }
    napi_delete_async_work(env, d->work);
    free(d->instance_id);
    free(d);
}

static napi_value js_attach_tun_fd(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value argv[2] = {NULL, NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);
    if (argc < 2) {
        napi_throw_type_error(env, NULL, "attachTunFd(instanceId, tunFd) requires 2 args");
        return NULL;
    }

    char *id = dup_napi_string(env, argv[0]);
    if (id == NULL) {
        id = strdup("");
    }
    int32_t tun_fd = -1;
    if (napi_get_value_int32(env, argv[1], &tun_fd) != napi_ok) {
        free(id);
        napi_throw_type_error(env, NULL, "tunFd must be an integer");
        return NULL;
    }

    AttachWorkData *d = (AttachWorkData *)calloc(1, sizeof(AttachWorkData));
    if (d == NULL) {
        free(id);
        napi_throw_error(env, NULL, "out of memory");
        return NULL;
    }
    d->instance_id = id;
    d->tun_fd = tun_fd;

    napi_value promise = NULL;
    napi_create_promise(env, &d->deferred, &promise);

    napi_value work_name = NULL;
    napi_create_string_utf8(env, "EasyTierAttachTunFd", NAPI_AUTO_LENGTH, &work_name);
    napi_create_async_work(env, NULL, work_name, attach_execute, attach_complete, d, &d->work);
    napi_queue_async_work(env, d->work);
    return promise;
}

/* ============================================================================
 * Async Work: collectInfoJson(id) -> Promise<string>
 * ============================================================================ */

typedef struct CollectWorkData {
    napi_async_work work;
    napi_deferred deferred;
    char *instance_id;
    char *json_out;
    size_t json_len;
    int32_t rc;
    char err_msg[512];
} CollectWorkData;

static void collect_execute(napi_env env, void *raw) {
    (void)env;
    CollectWorkData *d = (CollectWorkData *)raw;
    if (!ensure_core_loaded()) {
        d->rc = -100;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
        return;
    }
    if (g_fn_collect_info_json == NULL) {
        d->rc = -101;
        snprintf(d->err_msg, sizeof(d->err_msg),
                 "easytier_gui_collect_info_json symbol not exported by libnsh_platform_harmonyos.so");
        return;
    }

    size_t cap = 131072; /* 128 KiB initial buffer */
    char *buf = (char *)malloc(cap);
    if (buf == NULL) {
        d->rc = -102;
        snprintf(d->err_msg, sizeof(d->err_msg), "out of memory");
        return;
    }
    buf[0] = '\0';

    int32_t n = g_fn_collect_info_json(d->instance_id, buf, cap);
    if (n > 0 && (size_t)n >= cap && (size_t)n <= (4u * 1024u * 1024u)) {
        /* Grow with 4 KiB headroom if serialized telemetry exceeded initial 128 KiB buffer. */
        size_t next_cap = (size_t)n + 4096u;
        char *grown = (char *)realloc(buf, next_cap);
        if (grown != NULL) {
            buf = grown;
            cap = next_cap;
            n = g_fn_collect_info_json(d->instance_id, buf, cap);
        }
    }

    if (n >= 0) {
        size_t actual_len = (size_t)n;
        if (actual_len >= cap) {
            actual_len = cap - 1;
        }
        buf[actual_len] = '\0';
        d->json_out = buf;
        d->json_len = actual_len;
        d->rc = 0;
    } else {
        free(buf);
        d->rc = n;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
    }
}

static void collect_complete(napi_env env, napi_status status, void *raw) {
    CollectWorkData *d = (CollectWorkData *)raw;
    if (status == napi_ok && d->rc == 0) {
        napi_value str_val = NULL;
        napi_create_string_utf8(env, d->json_out ? d->json_out : "", d->json_len, &str_val);
        napi_resolve_deferred(env, d->deferred, str_val);
    } else {
        napi_reject_deferred(env, d->deferred, make_js_error(env, d->err_msg));
    }
    napi_delete_async_work(env, d->work);
    free(d->instance_id);
    free(d->json_out);
    free(d);
}

static napi_value js_collect_info_json(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value argv[1] = {NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);

    char *id = (argc >= 1 && argv[0] != NULL) ? dup_napi_string(env, argv[0]) : strdup("");
    if (id == NULL) {
        id = strdup("");
    }

    CollectWorkData *d = (CollectWorkData *)calloc(1, sizeof(CollectWorkData));
    if (d == NULL) {
        free(id);
        napi_throw_error(env, NULL, "out of memory");
        return NULL;
    }
    d->instance_id = id;

    napi_value promise = NULL;
    napi_create_promise(env, &d->deferred, &promise);

    napi_value work_name = NULL;
    napi_create_string_utf8(env, "EasyTierCollectInfoJson", NAPI_AUTO_LENGTH, &work_name);
    napi_create_async_work(env, NULL, work_name, collect_execute, collect_complete, d, &d->work);
    napi_queue_async_work(env, d->work);
    return promise;
}

static void mobile_tun_cfg_execute(napi_env env, void *raw) {
    (void)env;
    CollectWorkData *d = (CollectWorkData *)raw;
    if (!ensure_core_loaded()) {
        d->rc = -100;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
        return;
    }
    if (g_fn_get_mobile_tun_config_json == NULL) {
        d->rc = -101;
        snprintf(d->err_msg, sizeof(d->err_msg),
                 "easytier_gui_get_mobile_tun_config_json symbol not exported");
        return;
    }

    size_t cap = 65536;
    char *buf = (char *)malloc(cap);
    if (buf == NULL) {
        d->rc = -102;
        snprintf(d->err_msg, sizeof(d->err_msg), "out of memory");
        return;
    }
    buf[0] = '\0';

    int32_t n = g_fn_get_mobile_tun_config_json(d->instance_id, buf, cap);
    if (n > 0 && (size_t)n >= cap && (size_t)n <= (1024u * 1024u)) {
        size_t next_cap = (size_t)n + 4096u;
        char *grown = (char *)realloc(buf, next_cap);
        if (grown != NULL) {
            buf = grown;
            cap = next_cap;
            n = g_fn_get_mobile_tun_config_json(d->instance_id, buf, cap);
        }
    }

    if (n >= 0) {
        size_t actual_len = (size_t)n;
        if (actual_len >= cap) {
            actual_len = cap - 1;
        }
        buf[actual_len] = '\0';
        d->json_out = buf;
        d->json_len = actual_len;
        d->rc = 0;
    } else {
        free(buf);
        d->rc = n;
        copy_last_error(d->err_msg, sizeof(d->err_msg));
    }
}

static napi_value js_get_mobile_tun_config_json(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value argv[1] = {NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);

    char *id = (argc >= 1 && argv[0] != NULL) ? dup_napi_string(env, argv[0]) : strdup("");
    if (id == NULL) {
        id = strdup("");
    }

    CollectWorkData *d = (CollectWorkData *)calloc(1, sizeof(CollectWorkData));
    if (d == NULL) {
        free(id);
        napi_throw_error(env, NULL, "out of memory");
        return NULL;
    }
    d->instance_id = id;

    napi_value promise = NULL;
    napi_create_promise(env, &d->deferred, &promise);

    napi_value work_name = NULL;
    napi_create_string_utf8(env, "EasyTierGetMobileTunConfigJson", NAPI_AUTO_LENGTH, &work_name);
    napi_create_async_work(env, NULL, work_name, mobile_tun_cfg_execute, collect_complete, d, &d->work);
    napi_queue_async_work(env, d->work);
    return promise;
}

/* ============================================================================
 * Sync helpers: registerProtectCallback, clearProtectCallback, lastError, isAvailable
 * ============================================================================ */

static napi_value js_register_protect_callback(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value argv[1] = {NULL};
    napi_get_cb_info(env, info, &argc, argv, NULL, NULL);
    if (argc < 1) {
        napi_throw_type_error(env, NULL, "registerProtectCallback(cb) requires a function");
        return NULL;
    }

    napi_valuetype vtype = napi_undefined;
    if (napi_typeof(env, argv[0], &vtype) != napi_ok || vtype != napi_function) {
        napi_throw_type_error(env, NULL, "registerProtectCallback argument must be a function");
        return NULL;
    }

    if (!ensure_core_loaded()) {
        napi_value ret = NULL;
        napi_get_boolean(env, false, &ret);
        return ret;
    }

    clear_protect_internal();

    napi_value res_name = NULL;
    napi_create_string_utf8(env, "EasyTierSocketProtect", NAPI_AUTO_LENGTH, &res_name);

    napi_threadsafe_function tsfn = NULL;
    napi_status st = napi_create_threadsafe_function(
        env,
        argv[0],
        NULL,
        res_name,
        0, /* unlimited queue */
        1, /* initial thread count */
        NULL,
        NULL,
        NULL,
        call_js_protect,
        &tsfn);

    if (st != napi_ok || tsfn == NULL) {
        LOGE("napi_create_threadsafe_function failed status=%{public}d", (int)st);
        napi_value ret = NULL;
        napi_get_boolean(env, false, &ret);
        return ret;
    }

    pthread_mutex_lock(&g_protect_mu);
    g_protect_tsfn = tsfn;
    pthread_mutex_unlock(&g_protect_mu);

    g_fn_register_socket_protector(native_protect_trampoline);
    LOGI("Registered per-socket VpnConnection.protect(fd) trampoline");

    napi_value ok = NULL;
    napi_get_boolean(env, true, &ok);
    return ok;
}

static napi_value js_clear_protect_callback(napi_env env, napi_callback_info info) {
    (void)info;
    clear_protect_internal();
    napi_value undef = NULL;
    napi_get_undefined(env, &undef);
    return undef;
}

static napi_value js_last_error(napi_env env, napi_callback_info info) {
    (void)info;
    char buf[1024];
    copy_last_error(buf, sizeof(buf));
    napi_value str = NULL;
    napi_create_string_utf8(env, buf, NAPI_AUTO_LENGTH, &str);
    return str;
}

static napi_value js_is_available(napi_env env, napi_callback_info info) {
    (void)info;
    bool avail = ensure_core_loaded();
    napi_value ret = NULL;
    napi_get_boolean(env, avail, &ret);
    return ret;
}

/* ============================================================================
 * Module Init & Registration
 * ============================================================================ */

static napi_value init_module(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"startInstance", NULL, js_start_instance, NULL, NULL, NULL, napi_default, NULL},
        {"stopInstance", NULL, js_stop_instance, NULL, NULL, NULL, napi_default, NULL},
        {"attachTunFd", NULL, js_attach_tun_fd, NULL, NULL, NULL, napi_default, NULL},
        {"collectInfoJson", NULL, js_collect_info_json, NULL, NULL, NULL, napi_default, NULL},
        {"getMobileTunConfigJson", NULL, js_get_mobile_tun_config_json, NULL, NULL, NULL, napi_default, NULL},
        {"registerProtectCallback", NULL, js_register_protect_callback, NULL, NULL, NULL, napi_default, NULL},
        {"clearProtectCallback", NULL, js_clear_protect_callback, NULL, NULL, NULL, napi_default, NULL},
        {"lastError", NULL, js_last_error, NULL, NULL, NULL, napi_default, NULL},
        {"isAvailable", NULL, js_is_available, NULL, NULL, NULL, napi_default, NULL},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}

static napi_module easytier_vpn_napi_module = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = NULL,
    .nm_register_func = init_module,
    .nm_modname = "easytier_vpn_napi",
    .nm_priv = NULL,
    .reserved = {0},
};

__attribute__((constructor)) static void register_easytier_vpn_napi_module(void) {
    napi_module_register(&easytier_vpn_napi_module);
}
