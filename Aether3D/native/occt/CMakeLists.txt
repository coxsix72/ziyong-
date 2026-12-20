cmake_minimum_required(VERSION 3.20)
project(aether_occt_bridge LANGUAGES CXX)

find_package(OpenCASCADE REQUIRED COMPONENTS
 FoundationClasses
 ModelingData
 ModelingAlgorithms
 DataExchange
)

add_library(aether_occt_bridge SHARED src/aether_occt.cpp)
target_compile_features(aether_occt_bridge PUBLIC cxx_std_17)
target_include_directories(aether_occt_bridge PUBLIC include PRIVATE ${OpenCASCADE_INCLUDE_DIR})

set(AETHER_OCCT_LIBRARIES
 TKernel TKMath
 TKG2d TKG3d TKGeomBase TKBRep
 TKGeomAlgo TKTopAlgo TKPrim TKBO TKBool TKFillet TKOffset TKShHealing TKMesh
 TKXSBase
)
if(OpenCASCADE_VERSION VERSION_GREATER_EQUAL "7.8.0")
 list(APPEND AETHER_OCCT_LIBRARIES TKDE TKDESTEP)
else()
 list(APPEND AETHER_OCCT_LIBRARIES TKSTEP TKSTEPBase TKSTEPAttr TKSTEP209)
endif()
target_link_libraries(aether_occt_bridge PRIVATE ${AETHER_OCCT_LIBRARIES})

set_target_properties(aether_occt_bridge PROPERTIES
 POSITION_INDEPENDENT_CODE ON
 CXX_VISIBILITY_PRESET hidden
 VISIBILITY_INLINES_HIDDEN YES
 VERSION 0.1.0
 SOVERSION 0
 INSTALL_RPATH "$ORIGIN"
)
install(TARGETS aether_occt_bridge
 LIBRARY DESTINATION lib
 RUNTIME DESTINATION bin
 ARCHIVE DESTINATION lib
)
