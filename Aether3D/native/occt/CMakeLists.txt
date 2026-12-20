cmake_minimum_required(VERSION 3.20)
project(aether_occt_bridge LANGUAGES CXX)

set(AETHER_OCCT_ROOT "" CACHE PATH "Open CASCADE SDK prefix")
find_path(OpenCASCADE_INCLUDE_DIR BRepAlgoAPI_Fuse.hxx
 HINTS "${AETHER_OCCT_ROOT}/include/opencascade" /usr/include/opencascade
 REQUIRED
)

set(AETHER_OCCT_COMMON_TOOLKITS
 TKernel TKMath
 TKG2d TKG3d TKGeomBase TKBRep
 TKGeomAlgo TKTopAlgo TKPrim TKBO TKBool TKFillet TKOffset TKShHealing TKMesh
 TKXSBase
)
set(AETHER_OCCT_LIBRARIES)
foreach(toolkit IN LISTS AETHER_OCCT_COMMON_TOOLKITS)
 string(MAKE_C_IDENTIFIER "${toolkit}" toolkit_id)
 set(toolkit_library_var "AETHER_LIB_${toolkit_id}")
 find_library(${toolkit_library_var} NAMES "${toolkit}"
  HINTS "${AETHER_OCCT_ROOT}/lib"
  REQUIRED
 )
 list(APPEND AETHER_OCCT_LIBRARIES "${${toolkit_library_var}}")
endforeach()

find_library(AETHER_TKDESTEP NAMES TKDESTEP HINTS "${AETHER_OCCT_ROOT}/lib")
if(AETHER_TKDESTEP)
 find_library(AETHER_TKDE NAMES TKDE HINTS "${AETHER_OCCT_ROOT}/lib" REQUIRED)
 list(APPEND AETHER_OCCT_LIBRARIES "${AETHER_TKDESTEP}" "${AETHER_TKDE}")
else()
 foreach(toolkit TKSTEP TKSTEPBase TKSTEPAttr TKSTEP209)
  set(toolkit_library_var "AETHER_LIB_${toolkit}")
  find_library(${toolkit_library_var} NAMES "${toolkit}"
   HINTS "${AETHER_OCCT_ROOT}/lib"
   REQUIRED
  )
  list(APPEND AETHER_OCCT_LIBRARIES "${${toolkit_library_var}}")
 endforeach()
endif()

add_library(aether_occt_bridge SHARED src/aether_occt.cpp)
target_compile_features(aether_occt_bridge PUBLIC cxx_std_17)
target_include_directories(aether_occt_bridge PUBLIC include PRIVATE "${OpenCASCADE_INCLUDE_DIR}")
if(AETHER_OCCT_ROOT)
 target_link_directories(aether_occt_bridge PRIVATE "${AETHER_OCCT_ROOT}/lib")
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
