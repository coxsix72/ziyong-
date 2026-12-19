#define AETHER_OCCT_BUILD
#include "aether_occt.h"

#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <GProp_GProps.hxx>
#include <STEPControl_Writer.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <TopoDS_Shape.hxx>

#include <cmath>
#include <new>

struct AetherShape {
    TopoDS_Shape value;
};

namespace {
bool valid_positive(double value) {
    return std::isfinite(value) && value > 0.0;
}
}

extern "C" AetherOcctStatus aether_shape_make_box(
    double x, double y, double z, AetherShape** out_shape) {
    if (out_shape == nullptr) return AETHER_OCCT_INVALID_ARGUMENT;
    *out_shape = nullptr;
    if (!valid_positive(x) || !valid_positive(y) || !valid_positive(z))
        return AETHER_OCCT_INVALID_ARGUMENT;
    try {
        TopoDS_Shape shape = BRepPrimAPI_MakeBox(x, y, z).Shape();
        auto* result = new (std::nothrow) AetherShape{shape};
        if (result == nullptr) return AETHER_OCCT_KERNEL_FAILURE;
        *out_shape = result;
        return AETHER_OCCT_OK;
    } catch (...) {
        return AETHER_OCCT_KERNEL_FAILURE;
    }
}

extern "C" AetherOcctStatus aether_shape_make_cylinder(
    double radius, double height, AetherShape** out_shape) {
    if (out_shape == nullptr) return AETHER_OCCT_INVALID_ARGUMENT;
    *out_shape = nullptr;
    if (!valid_positive(radius) || !valid_positive(height))
        return AETHER_OCCT_INVALID_ARGUMENT;
    try {
        TopoDS_Shape shape = BRepPrimAPI_MakeCylinder(radius, height).Shape();
        auto* result = new (std::nothrow) AetherShape{shape};
        if (result == nullptr) return AETHER_OCCT_KERNEL_FAILURE;
        *out_shape = result;
        return AETHER_OCCT_OK;
    } catch (...) {
        return AETHER_OCCT_KERNEL_FAILURE;
    }
}

extern "C" AetherOcctStatus aether_shape_boolean(
    const AetherShape* left, const AetherShape* right, int operation,
    AetherShape** out_shape) {
    if (left == nullptr || right == nullptr || out_shape == nullptr)
        return AETHER_OCCT_INVALID_ARGUMENT;
    *out_shape = nullptr;
    try {
        TopoDS_Shape result_shape;
        if (operation == 0) {
            BRepAlgoAPI_Fuse operation_builder(left->value, right->value);
            operation_builder.Build();
            if (!operation_builder.IsDone()) return AETHER_OCCT_KERNEL_FAILURE;
            result_shape = operation_builder.Shape();
        } else if (operation == 1) {
            BRepAlgoAPI_Cut operation_builder(left->value, right->value);
            operation_builder.Build();
            if (!operation_builder.IsDone()) return AETHER_OCCT_KERNEL_FAILURE;
            result_shape = operation_builder.Shape();
        } else if (operation == 2) {
            BRepAlgoAPI_Common operation_builder(left->value, right->value);
            operation_builder.Build();
            if (!operation_builder.IsDone()) return AETHER_OCCT_KERNEL_FAILURE;
            result_shape = operation_builder.Shape();
        } else {
            return AETHER_OCCT_INVALID_ARGUMENT;
        }
        auto* result = new (std::nothrow) AetherShape{result_shape};
        if (result == nullptr) return AETHER_OCCT_KERNEL_FAILURE;
        *out_shape = result;
        return AETHER_OCCT_OK;
    } catch (...) {
        return AETHER_OCCT_KERNEL_FAILURE;
    }
}

extern "C" AetherOcctStatus aether_shape_volume(
    const AetherShape* shape, double* out_volume) {
    if (shape == nullptr || out_volume == nullptr) return AETHER_OCCT_INVALID_ARGUMENT;
    *out_volume = 0.0;
    try {
        GProp_GProps properties;
        BRepGProp::VolumeProperties(shape->value, properties);
        const double volume = properties.Mass();
        if (!std::isfinite(volume)) return AETHER_OCCT_KERNEL_FAILURE;
        *out_volume = volume;
        return AETHER_OCCT_OK;
    } catch (...) {
        return AETHER_OCCT_KERNEL_FAILURE;
    }
}

extern "C" AetherOcctStatus aether_shape_export_step(
    const AetherShape* shape, const char* utf8_path) {
    if (shape == nullptr || utf8_path == nullptr || utf8_path[0] == '\0')
        return AETHER_OCCT_INVALID_ARGUMENT;
    try {
        STEPControl_Writer writer;
        if (writer.Transfer(shape->value, STEPControl_AsIs) != IFSelect_RetDone)
            return AETHER_OCCT_IO_FAILURE;
        return writer.Write(utf8_path) == IFSelect_RetDone
            ? AETHER_OCCT_OK : AETHER_OCCT_IO_FAILURE;
    } catch (...) {
        return AETHER_OCCT_IO_FAILURE;
    }
}

extern "C" void aether_shape_destroy(AetherShape* shape) {
    delete shape;
}
