cmake_minimum_required(VERSION 3.20)
project(aether_occt_bridge LANGUAGES CXX)

find_package(OpenCASCADE REQUIRED)

set(AETHER_OCCT_LIBRARIES
    TKSTEP TKSTEP209 TKSTEPAttr TKSTEPBase TKXSBase
    TKMesh TKFillet TKOffset TKBool TKBO TKPrim
    TKTopAlgo TKGeomAlgo TKBRep TKGeomBase TKG3d TKG2d TKMath TKernel
)

add_library(aether_occt_bridge STATIC src/aether_occt.cpp)
target_compile_features(aether_occt_bridge PUBLIC cxx_std_17)
target_include_directories(aether_occt_bridge
    PUBLIC include
    PRIVATE ${OpenCASCADE_INCLUDE_DIR} ${OpenCASCADE_INCLUDE_DIRS}
)
target_link_libraries(aether_occt_bridge PUBLIC ${AETHER_OCCT_LIBRARIES})
set_target_properties(aether_occt_bridge PROPERTIES
    POSITION_INDEPENDENT_CODE ON
    CXX_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN YES
)

file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "DIR=${OpenCASCADE_LIBRARY_DIR}\n")
foreach(dir IN LISTS OpenCASCADE_LIBRARY_DIRS)
    file(APPEND "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "DIR=${dir}\n")
endforeach()
foreach(lib IN LISTS AETHER_OCCT_LIBRARIES)
    file(APPEND "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" "LIB=${lib}\n")
endforeach()

install(TARGETS aether_occt_bridge ARCHIVE DESTINATION lib)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/aether_occt_link.txt" DESTINATION share)
