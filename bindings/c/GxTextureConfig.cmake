# Drop-in CMake package config for prebuilt gx-texture C release archives.
#
# Usage:
#   list(APPEND CMAKE_PREFIX_PATH "/path/to/gx-texture-c-<target>")
#   find_package(GxTexture REQUIRED)
#   target_link_libraries(my_app PRIVATE GxTexture::static)  # or GxTexture::shared

get_filename_component(_gx_root "${CMAKE_CURRENT_LIST_DIR}/../../.." ABSOLUTE)

if(NOT TARGET GxTexture::static)
    if(WIN32 AND MSVC)
        set(_gx_static_lib "${_gx_root}/lib/gx_texture.lib")
    else()
        set(_gx_static_lib "${_gx_root}/lib/libgx_texture.a")
    endif()
    if(EXISTS "${_gx_static_lib}")
        add_library(GxTexture::static STATIC IMPORTED)
        set_target_properties(GxTexture::static PROPERTIES
            IMPORTED_LOCATION "${_gx_static_lib}"
            INTERFACE_INCLUDE_DIRECTORIES "${_gx_root}/include"
            INTERFACE_COMPILE_DEFINITIONS "GX_TEXTURE_STATIC"
        )
        if(WIN32)
            set_property(TARGET GxTexture::static APPEND PROPERTY INTERFACE_LINK_LIBRARIES ws2_32 userenv bcrypt ntdll)
        elseif(APPLE)
            set_property(TARGET GxTexture::static APPEND PROPERTY INTERFACE_LINK_LIBRARIES pthread dl m)
        else()
            set_property(TARGET GxTexture::static APPEND PROPERTY INTERFACE_LINK_LIBRARIES pthread dl m)
        endif()
    endif()
endif()

if(NOT TARGET GxTexture::shared)
    if(WIN32 AND MSVC)
        set(_gx_shared_lib "${_gx_root}/lib/gx_texture.dll")
        set(_gx_import_lib "${_gx_root}/lib/gx_texture.dll.lib")
    elseif(APPLE)
        set(_gx_shared_lib "${_gx_root}/lib/libgx_texture.dylib")
    else()
        set(_gx_shared_lib "${_gx_root}/lib/libgx_texture.so")
    endif()
    if(EXISTS "${_gx_shared_lib}")
        add_library(GxTexture::shared SHARED IMPORTED)
        set_target_properties(GxTexture::shared PROPERTIES
            IMPORTED_LOCATION "${_gx_shared_lib}"
            INTERFACE_INCLUDE_DIRECTORIES "${_gx_root}/include"
        )
        if(DEFINED _gx_import_lib AND EXISTS "${_gx_import_lib}")
            set_target_properties(GxTexture::shared PROPERTIES IMPORTED_IMPLIB "${_gx_import_lib}")
        endif()
    endif()
endif()

if(NOT TARGET GxTexture::GxTexture)
    if(TARGET GxTexture::static)
        add_library(GxTexture::GxTexture ALIAS GxTexture::static)
    elseif(TARGET GxTexture::shared)
        add_library(GxTexture::GxTexture ALIAS GxTexture::shared)
    endif()
endif()

unset(_gx_root)
unset(_gx_static_lib)
unset(_gx_shared_lib)
unset(_gx_import_lib)
