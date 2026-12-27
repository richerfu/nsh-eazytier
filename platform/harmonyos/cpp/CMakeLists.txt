cmake_minimum_required(VERSION 3.5.0)
project(easytier_vpn_napi LANGUAGES C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

add_library(easytier_vpn_napi SHARED easytier_vpn_napi.c)

target_compile_options(easytier_vpn_napi PRIVATE
    -Wall
    -Wextra
    -fvisibility=hidden
)

# Pure C11 shim: depends ONLY on system OHOS NDK libs (libace_napi.z.so,
# libhilog_ndk.z.so, libc.so) — zero libc++_shared.so requirement.
target_link_libraries(easytier_vpn_napi PUBLIC
    ace_napi.z
    hilog_ndk.z
    dl
)
