cmake_minimum_required(VERSION 3.20)

project(RBO_Native
    VERSION 0.1.0
    DESCRIPTION "Independent native compatibility engine for user-provided RBO installations"
    LANGUAGES CXX
)

option(RBO_NATIVE_BUILD_TESTS "Build RBO Native tests" OFF)

add_executable(rbo-native
    src/app/main.cpp
)

target_compile_features(rbo-native PRIVATE cxx_std_20)

if(MSVC)
    target_compile_options(rbo-native PRIVATE /W4 /permissive-)
else()
    target_compile_options(rbo-native PRIVATE -Wall -Wextra -Wpedantic)
endif()

if(RBO_NATIVE_BUILD_TESTS)
    enable_testing()
    message(STATUS "Tests are not implemented in the foundation scaffold yet.")
endif()
