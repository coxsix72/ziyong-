cmake_minimum_required(VERSION 3.20)
project(aether_occt_bridge LANGUAGES CXX)

find_package(OpenCASCADE REQUIRED)

# Prefer the exact directory discovered by the Android toolchain setup, then
# include all common OCCT package layouts. OCCT's config package may expose
# LIBRARY_DIR inconsistently across static Android installs.
set(AETHER_OCCT_LIBRARY_HINTS)
if(AETHER_OCCT_LIBRARY_DIR)
    list(APPEND AETHER_OCCT_LIBRARY_HINTS "${AETHER_OCCT_LIBRARY_DIR}")
endif()
list(APPEND AETHER_OCCT_LIBRARY_HINTS ${OpenCASCADE_LIBRARY_DIR} ${OpenCASCADE_LIBRARY_DIRS})
foreach(prefix IN LISTS CMAKE_PREFIX_PATH)
    list(APPEND AETHER_OCCT_LIBRARY_HINTS
        "${prefix}/lib"
        "${prefix}/lib/opencascade"
        "${prefix}/lib64"
        "${prefix}/lib/${CMAKE_LIBRARY_ARCHITECTURE}"
    )
endforeach()
list(REMOVE_DUPLICATES AETHER_OCCT_LIBRARY_HINTS)

# OCCT 7.6/7.8 ships TKSTEP*; 7.9+ consolidates the translators into TKDESTEP/TKDE.
set(AETHER_OCCT_TOOLKITS
    TKMesh TKFillet TKOffset TKBool TKBO TKPrim
    TKTopAlgo TKGeomAlgo TKBRep TKGeomBase TKG3d TKG2d TKMath TKernel
    TKXSBase
)
find_library(AETHER_OCCT_STEP_DE_LIBRARY NAMES TKDESTEP
    HINTS ${AETHER_OCCT_LIBRARY_HINTS}
    NO_CMAKE_FIND_ROOT_PATH)
if(AETHER_OCCT_EXPECT_TKDE OR AETHER_OCCT_STEP_DE_LIBRARY)
    if(NOT AETHER_OCCT_STEP_DE_LIBRARY)
        message(FATAL_ERROR
            "Expected OCCT 8 DataExchange toolkit TKDESTEP, but it was not found. "
            "AETHER_OCCT_LIBRARY_DIR='${AETHER_OCCT_LIBRARY_DIR}', "
            "search hints='${AETHER_OCCT_LIBRARY_HINTS}'. "
            "Android NDK root-path rewriting is disabled for toolkit lookup.")
    endif()
    find_library(AETHER_OCCT_DE_LIBRARY NAMES TKDE
        HINTS ${AETHER_OCCT_LIBRARY_HINTS}
        NO_CMAKE_FIND_ROOT_PATH)
    if(NOT AETHER_OCCT_DE_LIBRARY)
        message(FATAL_ERROR
            "Found TKDESTEP at '${AETHER_OCCT_STEP_DE_LIBRARY}' but not TKDE. "
            "Search hints: ${AETHER_OCCT_LIBRARY_HINTS}")
    endif()
    list(PREPEND AETHER_OCCT_TOOLKITS TKDESTEP TKDE)
else()
    list(PREPEND AETHER_OCCT_TOOLKITS TKSTEP TKSTEP209 TKSTEPAttr TKSTEPBase)
endif()

set(AETHER_OCCT_LINK_LIBRARIES)
foreach(toolkit IN LISTS AETHER_OCCT_TOOLKITS)
    find_library(AETHER_OCCT_LIB_${toolkit} NAMES ${toolkit}
        HINTS ${AETHER_OCCT_LIBRARY_HINTS}
        NO_CMAKE_FIND_ROOT_PATH)
    if(NOT AETHER_OCCT_LIB_${toolkit})
        message(FATAL_ERROR "Required Open CASCADE toolkit not found: ${toolkit}. Searched: ${AETHER_OCCT_LIBRARY_HINTS}")
    endif()
    list(APPEND AETHER_OCCT_LINK_LIBRARIES ${AETHER_OCCT_LIB_${toolkit}})
endforeach()

add_library(aether_occt_bridge STATIC src/aether_occt.cpp)
target_compile_features(aether_occt_bridge PUBLIC cxx_std_17)
target_include_directories(aether_occt_bridge
    PUBLIC include
    PRIVATE ${OpenCASCADE_INCLUDE_DIR} ${OpenCASCADE_INCLUDE_DIRS}
)
target_link_libraries(aether_occt_bridge PUBLIC ${AETHER_OCCT_LINK_LIBRARIES})
set_target_properties(aether_occt_bridge PROPERTIES
    POSITION_INDEPENDENT_CODE ON
    CXX_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN YES
)

file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "")
foreach(dir IN LISTS OpenCASCADE_LIBRARY_DIR OpenCASCADE_LIBRARY_DIRS)
    if(dir)
        file(APPEND "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "DIR=${dir}\n")
    endif()
endforeach()
foreach(lib IN LISTS AETHER_OCCT_LINK_LIBRARIES)
    file(APPEND "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "LIB=${lib}\n")
endforeach()

install(TARGETS aether_occt_bridge ARCHIVE DESTINATION lib)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" DESTINATION share)
