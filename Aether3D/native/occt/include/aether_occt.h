#ifndef AETHER_OCCT_H
#define AETHER_OCCT_H
#include <stdint.h>
#include <stddef.h>
#if defined(_WIN32)
  #if defined(AETHER_OCCT_BUILD)
    #define AETHER_OCCT_API __declspec(dllexport)
  #else
    #define AETHER_OCCT_API __declspec(dllimport)
  #endif
#else
  #define AETHER_OCCT_API __attribute__((visibility("default")))
#endif
#ifdef __cplusplus
extern "C" {
#endif
typedef struct AetherShape AetherShape;
typedef enum AetherOcctStatus {
 AETHER_OCCT_OK=0, AETHER_OCCT_INVALID_ARGUMENT=1,
 AETHER_OCCT_KERNEL_FAILURE=2, AETHER_OCCT_IO_FAILURE=3
} AetherOcctStatus;
AETHER_OCCT_API AetherOcctStatus aether_shape_make_box(double x,double y,double z,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_sphere(double radius,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_cylinder(double radius,double height,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_cone(double radius1,double radius2,double height,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_torus(double major_radius,double minor_radius,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_nurbs_surface(
 const double* poles_xyz,size_t u_count,size_t v_count,int u_degree,int v_degree,
 const double* u_knots,const int* u_multiplicities,size_t u_knot_count,
 const double* v_knots,const int* v_multiplicities,size_t v_knot_count,
 const double* weights,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_extrude(const AetherShape* profile,double dx,double dy,double dz,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_revolve_z(const AetherShape* profile,double angle_radians,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_loft(const double* sections_xyz,size_t section_count,size_t points_per_section,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_boolean(const AetherShape* left,const AetherShape* right,int operation,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_fillet_all_edges(const AetherShape* shape,double radius,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_chamfer_all_edges(const AetherShape* shape,double distance,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_tessellate(const AetherShape* shape,double linear_deflection,double angular_deflection,double** out_vertices,size_t* out_vertex_count,uint32_t** out_triangles,size_t* out_triangle_count);
AETHER_OCCT_API void aether_free_vertices(double* buffer);
AETHER_OCCT_API void aether_free_triangles(uint32_t* buffer);
AETHER_OCCT_API AetherOcctStatus aether_shape_volume(const AetherShape* shape,double* out_volume);
AETHER_OCCT_API AetherOcctStatus aether_shape_is_valid(const AetherShape* shape,int* out_valid);
AETHER_OCCT_API AetherOcctStatus aether_shape_export_step(const AetherShape* shape,const char* utf8_path);
AETHER_OCCT_API AetherOcctStatus aether_shape_import_step(const char* utf8_path,AetherShape** out_shape);
AETHER_OCCT_API void aether_shape_destroy(AetherShape* shape);
#ifdef __cplusplus
}
#endif
#endif
