cmake_minimum_required(VERSION 3.22.1)
project(djk_spirv_link LANGUAGES C CXX)

# Point these at the locally supplied, matching Khronos source trees.
# No FetchContent or network access, no change to the game Cargo graph.
if(NOT EXISTS "${SPIRV_TOOLS_SOURCE_DIR}/CMakeLists.txt")
  message(FATAL_ERROR "Set SPIRV_TOOLS_SOURCE_DIR to your SPIRV-Tools checkout")
endif()
if(NOT EXISTS "${SPIRV-Headers_SOURCE_DIR}/include/spirv/unified1/spirv.hpp")
  message(FATAL_ERROR "Set SPIRV-Headers_SOURCE_DIR to your SPIRV-Headers checkout")
endif()
set(SPIRV_SKIP_TESTS ON CACHE BOOL "" FORCE)
set(SPIRV_SKIP_EXECUTABLES ON CACHE BOOL "" FORCE)
set(SPIRV_TOOLS_BUILD_STATIC ON CACHE BOOL "" FORCE)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(SPIRV_WERROR OFF CACHE BOOL "" FORCE)
# Native static helper needs neither allocator download nor install targets.
set(SPIRV_TOOLS_USE_MIMALLOC OFF CACHE BOOL "" FORCE)
set(SPIRV_TOOLS_USE_MIMALLOC_IN_STATIC_BUILD OFF CACHE BOOL "" FORCE)
set(SKIP_SPIRV_TOOLS_INSTALL ON CACHE BOOL "" FORCE)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
add_subdirectory("${SPIRV_TOOLS_SOURCE_DIR}" spirv-tools EXCLUDE_FROM_ALL)
add_library(djk_spirv_link SHARED link.cpp)
target_compile_features(djk_spirv_link PRIVATE cxx_std_17)
target_link_libraries(djk_spirv_link PRIVATE SPIRV-Tools-link SPIRV-Tools-opt SPIRV-Tools-static)
set_target_properties(djk_spirv_link PROPERTIES CXX_VISIBILITY_PRESET hidden VISIBILITY_INLINES_HIDDEN YES)

# Explicit standalone smoke target; not built by the game or the normal DLL target.
add_executable(djk_spirv_link_smoke EXCLUDE_FROM_ALL smoke.cpp)
target_compile_features(djk_spirv_link_smoke PRIVATE cxx_std_17)
target_link_libraries(djk_spirv_link_smoke PRIVATE djk_spirv_link SPIRV-Tools-static)

if(WIN32)
  add_executable(djk_vulkan_gpl_probe EXCLUDE_FROM_ALL gpl_probe.cpp)
  target_compile_features(djk_vulkan_gpl_probe PRIVATE cxx_std_17)
  target_include_directories(djk_vulkan_gpl_probe PRIVATE "$ENV{VULKAN_SDK}/include")
endif()
