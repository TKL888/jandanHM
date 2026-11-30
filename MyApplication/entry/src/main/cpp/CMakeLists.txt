cmake_minimum_required(VERSION 3.4.1)
project(jandan_core)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# Hvigor sets OHOS_ARCH to the ABI currently being built (arm64-v8a, x86_64...).
# rust_core/build_ohos.ps1 places the matching Rust staticlib in that folder.
if(NOT DEFINED OHOS_ARCH OR OHOS_ARCH STREQUAL "")
    set(OHOS_ARCH "arm64-v8a")
endif()

set(RUST_STATIC_LIB "${CMAKE_CURRENT_SOURCE_DIR}/thirdparty/rust/${OHOS_ARCH}/librust_core.a")
if(NOT EXISTS "${RUST_STATIC_LIB}")
    message(FATAL_ERROR
        "Rust static library missing: ${RUST_STATIC_LIB}\n"
        "Run: powershell -File ../../../../rust_core/build_ohos.ps1 -NdkHome \"<DevEco>/sdk/default/openharmony/native\"")
endif()

add_library(rust_core STATIC IMPORTED)
set_target_properties(rust_core PROPERTIES IMPORTED_LOCATION "${RUST_STATIC_LIB}")

# libjandan_core.so is loaded by ArkTS via `import ... from 'libjandan_core.so'`.
add_library(jandan_core SHARED napi_bridge.cpp)

target_link_libraries(jandan_core PRIVATE
    rust_core
    libace_napi.z.so
    dl
    m
)
