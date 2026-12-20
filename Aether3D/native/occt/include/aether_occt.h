#ifndef AETHER_OCCT_H
#define AETHER_OCCT_H
#include <stdint.h>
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
    AETHER_OCCT_OK = 0, AETHER_OCCT_INVALID_ARGUMENT = 1,
    AETHER_OCCT_KERNEL_FAILURE = 2, AETHER_OCCT_IO_FAILURE = 3,
    AETHER_OCCT_INVALID_TOPOLOGY = 4
} AetherOcctStatus;
/* All dimensions use the model's linear unit. Boolean op: 0 fuse, 1 cut, 2 common. */
AETHER_OCCT_API AetherOcctStatus aether_shape_make_box(double x,double y,double z,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_cylinder(double radius,double height,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_sphere(double radius,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_cone(double radius1,double radius2,double height,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_torus(double major_radius,double minor_radius,AetherShape** out_shape);
/* Builds a rational/non-rational tensor-product B-spline surface patch from row-major control points. */
AETHER_OCCT_API AetherOcctStatus aether_shape_make_bspline_surface(
    const double* xyz,const double* weights,uint32_t count_u,uint32_t count_v,
    uint32_t degree_u,uint32_t degree_v,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_translate(const AetherShape* shape,double dx,double dy,double dz,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_boolean(const AetherShape* left,const AetherShape* right,int operation,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_fillet(const AetherShape* shape,double radius,AetherShape** out_shape);\nAETHER_OCCT_API AetherOcctStatus aether_shape_chamfer(const AetherShape* shape,double distance,AetherShape** out_shape);\nAETHER_OCCT_API AetherOcctStatus aether_shape_extrude(const AetherShape* shape,double dx,double dy,double dz,AetherShape** out_shape);\nAETHER_OCCT_API AetherOcctStatus aether_shape_revolve(const AetherShape* shape,double ox,double oy,double oz,double ax,double ay,double az,double angle,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_volume(const AetherShape* shape,double* out_volume);
AETHER_OCCT_API AetherOcctStatus aether_shape_area(const AetherShape* shape,double* out_area);
AETHER_OCCT_API AetherOcctStatus aether_shape_is_valid(const AetherShape* shape,int* out_valid);
AETHER_OCCT_API AetherOcctStatus aether_shape_export_step(const AetherShape* shape,const char* utf8_path);
AETHER_OCCT_API AetherOcctStatus aether_shape_import_step(const char* utf8_path,AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_triangulate(const AetherShape* shape,double** xyz,uint32_t* vertex_count,uint32_t** triangles,uint32_t* triangle_count);
AETHER_OCCT_API void aether_shape_free_buffer(void* buffer);
AETHER_OCCT_API void aether_shape_destroy(AetherShape* shape);
#ifdef __cplusplus
}
#endif
#endif
