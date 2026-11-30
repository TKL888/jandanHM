// Thin NAPI bridge over the Rust core's C ABI. All heavy work (HTTP, parsing,
// disk I/O) runs on napi_async_work so the ArkUI thread is never blocked.

#include <napi/common.h>
#include <napi/native_api.h>

#include <cstddef>
#include <cstring>
#include <new>
#include <string>

extern "C" {
int jd_init(const char *dataDir);
int jd_call(const char *requestJson, char **outJson);
void jd_free_string(char *ptr);
}

namespace {

constexpr const char *kFallbackError =
    "{\"ok\":false,\"error\":{\"kind\":\"internal\",\"message\":\"核心库无响应\",\"retryable\":true}}";

std::string JsonEscape(const std::string &input) {
    std::string out;
    out.reserve(input.size() + 8);
    for (unsigned char c : input) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    static const char *hex = "0123456789abcdef";
                    out += "\\u00";
                    out += hex[c >> 4];
                    out += hex[c & 0x0f];
                } else {
                    out += static_cast<char>(c);
                }
        }
    }
    return out;
}

bool ReadString(napi_env env, napi_value value, std::string &out) {
    if (value == nullptr) {
        return false;
    }
    napi_valuetype type;
    if (napi_typeof(env, value, &type) != napi_ok || type != napi_string) {
        return false;
    }
    size_t length = 0;
    if (napi_get_value_string_utf8(env, value, nullptr, 0, &length) != napi_ok) {
        return false;
    }
    out.assign(length + 1, '\0');
    size_t written = 0;
    if (napi_get_value_string_utf8(env, value, &out[0], length + 1, &written) != napi_ok) {
        return false;
    }
    out.resize(written);
    return true;
}

struct CallContext {
    napi_async_work work = nullptr;
    napi_deferred deferred = nullptr;
    std::string request;
    std::string response;
    int code = 0;
};

void ExecuteWork(napi_env, void *data) {
    auto *ctx = static_cast<CallContext *>(data);
    char *out = nullptr;
    ctx->code = jd_call(ctx->request.c_str(), &out);
    if (out != nullptr) {
        ctx->response = out;
        jd_free_string(out);
    } else {
        ctx->response = kFallbackError;
        ctx->code = 4;
    }
    if (ctx->response.empty()) {
        ctx->response = kFallbackError;
    }
}

void CompleteWork(napi_env env, napi_status status, void *data) {
    auto *ctx = static_cast<CallContext *>(data);
    napi_value result = nullptr;
    napi_create_string_utf8(env, ctx->response.c_str(), NAPI_AUTO_LENGTH, &result);

    if (status == napi_ok && ctx->code == 0) {
        napi_resolve_deferred(env, ctx->deferred, result);
    } else {
        napi_value message = nullptr;
        napi_create_string_utf8(env, "Rust core call failed", NAPI_AUTO_LENGTH, &message);
        napi_value error = nullptr;
        napi_create_error(env, nullptr, message, &error);
        napi_reject_deferred(env, ctx->deferred, error);
    }

    if (ctx->work != nullptr) {
        napi_delete_async_work(env, ctx->work);
    }
    delete ctx;
}

napi_value InitCore(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);

    std::string dataDir;
    bool ok = argc >= 1 && ReadString(env, args[0], dataDir) && !dataDir.empty();
    if (ok) {
        ok = (jd_init(dataDir.c_str()) == 0);
    }
    napi_value result = nullptr;
    napi_get_boolean(env, ok, &result);
    return result;
}

napi_value Call(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);

    std::string method;
    std::string params;
    if (argc < 1 || !ReadString(env, args[0], method) || method.empty()) {
        napi_throw_error(env, nullptr, "call(method, paramsJson): method is required");
        return nullptr;
    }
    if (argc < 2 || !ReadString(env, args[1], params) || params.empty()) {
        params = "{}";
    }

    napi_deferred deferred = nullptr;
    napi_value promise = nullptr;
    if (napi_create_promise(env, &deferred, &promise) != napi_ok) {
        return nullptr;
    }

    auto *ctx = new (std::nothrow) CallContext();
    if (ctx == nullptr) {
        napi_throw_error(env, nullptr, "out of memory");
        return nullptr;
    }
    ctx->deferred = deferred;
    ctx->request = "{\"method\":\"" + JsonEscape(method) + "\",\"params\":" + params + "}";

    napi_value resourceName = nullptr;
    napi_create_string_utf8(env, "jandanCoreCall", NAPI_AUTO_LENGTH, &resourceName);
    if (napi_create_async_work(env, nullptr, resourceName, ExecuteWork, CompleteWork, ctx, &ctx->work) != napi_ok) {
        delete ctx;
        napi_throw_error(env, nullptr, "failed to schedule native work");
        return nullptr;
    }
    napi_queue_async_work(env, ctx->work);
    return promise;
}

napi_value Export(napi_env env, napi_value exports) {
    napi_property_descriptor properties[] = {
        {"init", nullptr, InitCore, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"call", nullptr, Call, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(properties) / sizeof(properties[0]), properties);
    return exports;
}

// Library file name must match: import ... from 'libjandan_core.so'
static napi_module g_module = {
    1,                  // nm_version
    0,                  // nm_flags
    nullptr,            // nm_filename
    Export,             // nm_register_func
    "jandan_core",      // nm_modname
    nullptr,            // nm_priv
    {nullptr, nullptr, nullptr, nullptr},
};

}  // namespace

extern "C" __attribute__((constructor)) void RegisterJandanCoreModule(void) {
    napi_module_register(&g_module);
}
