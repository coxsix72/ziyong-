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
    AETHER_OCCT_OK = 0,
    AETHER_OCCT_INVALID_ARGUMENT = 1,
    AETHER_OCCT_KERNEL_FAILURE = 2,
    AETHER_OCCT_IO_FAILURE = 3
} AetherOcctStatus;

/* All dimensions are in the document's current linear unit. */
AETHER_OCCT_API AetherOcctStatus aether_shape_make_box(
    double x, double y, double z, AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_make_cylinder(
    double radius, double height, AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_boolean(
    const AetherShape* left, const AetherShape* right, int operation,
    AetherShape** out_shape);
AETHER_OCCT_API AetherOcctStatus aether_shape_volume(
    const AetherShape* shape, double* out_volume);
AETHER_OCCT_API AetherOcctStatus aether_shape_export_step(
    const AetherShape* shape, const char* utf8_path);
AETHER_OCCT_API void aether_shape_destroy(AetherShape* shape);

#ifdef __cplusplus
}
#endif

#endif
