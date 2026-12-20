#define AETHER_OCCT_BUILD
#include "aether_occt.h"
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <gp_Ax1.hxx>
#include <gp_Dir.hxx>
#include <gp_Vec.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRep_Tool.hxx>
#include <Poly_Triangulation.hxx>
#include <TopLoc_Location.hxx>
#include <TopAbs_Orientation.hxx>
#include <GProp_GProps.hxx>
#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <Geom_BSplineSurface.hxx>
#include <TColgp_Array2OfPnt.hxx>
#include <TColStd_Array1OfReal.hxx>
#include <TColStd_Array1OfInteger.hxx>
#include <TColStd_Array2OfReal.hxx>
#include <TopoDS_Shape.hxx>
#include <TopExp_Explorer.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopoDS.hxx>
#include <gp_Pnt.hxx>
#include <cmath>
#include <new>
#include <vector>
#include <algorithm>

struct AetherShape { TopoDS_Shape value; };
namespace {
bool positive(double v){return std::isfinite(v)&&v>0.0;}
AetherOcctStatus wrap_shape(const TopoDS_Shape& s,AetherShape** out){
 if(s.IsNull()) return AETHER_OCCT_KERNEL_FAILURE;
 auto* p=new(std::nothrow) AetherShape{s};
 if(!p)return AETHER_OCCT_KERNEL_FAILURE;
 *out=p; return AETHER_OCCT_OK;
}
}
extern "C" AetherOcctStatus aether_shape_make_box(double x,double y,double z,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!positive(x)||!positive(y)||!positive(z))return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeBox(x,y,z).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_sphere(double r,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!positive(r))return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeSphere(r).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_cylinder(double r,double h,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!positive(r)||!positive(h))return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeCylinder(r,h).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_cone(double r1,double r2,double h,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!std::isfinite(r1)||!std::isfinite(r2)||r1<0.0||r2<0.0||(r1==0.0&&r2==0.0)||!positive(h))return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeCone(r1,r2,h).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_torus(double major,double minor,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!positive(major)||!positive(minor)||minor>=major)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeTorus(major,minor).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_nurbs_surface(
 const double* poles,size_t nu,size_t nv,int du,int dv,
 const double* uk,const int* um,size_t nuk,const double* vk,const int* vm,size_t nvk,
 const double* weights,AetherShape** out){
 if(!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(!poles||!uk||!um||!vk||!vm||nu<2||nv<2||du<1||dv<1||du>=static_cast<int>(nu)||dv>=static_cast<int>(nv)||nuk<2||nvk<2)return AETHER_OCCT_INVALID_ARGUMENT;
 try{
  TColgp_Array2OfPnt p(1,static_cast<Standard_Integer>(nu),1,static_cast<Standard_Integer>(nv));
  TColStd_Array2OfReal w(1,static_cast<Standard_Integer>(nu),1,static_cast<Standard_Integer>(nv));
  for(size_t i=0;i<nu;i++)for(size_t j=0;j<nv;j++){
   const size_t k=(i*nv+j)*3; const double x=poles[k],y=poles[k+1],z=poles[k+2];
   const double wt=weights?weights[i*nv+j]:1.0;
   if(!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(z)||!positive(wt))return AETHER_OCCT_INVALID_ARGUMENT;
   p.SetValue(static_cast<int>(i+1),static_cast<int>(j+1),gp_Pnt(x,y,z));
   w.SetValue(static_cast<int>(i+1),static_cast<int>(j+1),wt);
  }
  TColStd_Array1OfReal uknots(1,static_cast<int>(nuk)); TColStd_Array1OfInteger umults(1,static_cast<int>(nuk));
  TColStd_Array1OfReal vknots(1,static_cast<int>(nvk)); TColStd_Array1OfInteger vmults(1,static_cast<int>(nvk));
  for(size_t i=0;i<nuk;i++){if(!std::isfinite(uk[i])||um[i]<1)return AETHER_OCCT_INVALID_ARGUMENT;uknots.SetValue(static_cast<int>(i+1),uk[i]);umults.SetValue(static_cast<int>(i+1),um[i]);}
  for(size_t i=0;i<nvk;i++){if(!std::isfinite(vk[i])||vm[i]<1)return AETHER_OCCT_INVALID_ARGUMENT;vknots.SetValue(static_cast<int>(i+1),vk[i]);vmults.SetValue(static_cast<int>(i+1),vm[i]);}
  Handle(Geom_BSplineSurface) surface;
  if(weights) surface=new Geom_BSplineSurface(p,w,uknots,vknots,umults,vmults,du,dv);
  else surface=new Geom_BSplineSurface(p,uknots,vknots,umults,vmults,du,dv);
  BRepBuilderAPI_MakeFace face(surface,1.0e-7);
  if(!face.IsDone())return AETHER_OCCT_KERNEL_FAILURE;
  return wrap_shape(face.Shape(),out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_extrude(const AetherShape* profile,double dx,double dy,double dz,AetherShape** out){
 if(!profile||!out||!std::isfinite(dx)||!std::isfinite(dy)||!std::isfinite(dz)||(dx*dx+dy*dy+dz*dz)<=1.0e-18)return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{BRepPrimAPI_MakePrism prism(profile->value,gp_Vec(dx,dy,dz),Standard_True,Standard_True);if(!prism.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(prism.Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_revolve_z(const AetherShape* profile,double angle,AetherShape** out){
 if(!profile||!out||!std::isfinite(angle)||std::abs(angle)<=1.0e-12||std::abs(angle)>2.0*std::acos(-1.0)+1.0e-9)return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{BRepPrimAPI_MakeRevol revol(profile->value,gp_Ax1(gp_Pnt(0,0,0),gp_Dir(0,0,1)),angle,Standard_True);if(!revol.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(revol.Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_loft(const double* sections,size_t section_count,size_t points_per_section,AetherShape** out){
 if(!sections||!out||section_count<2||points_per_section<3||section_count>10000||points_per_section>10000)return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{
  BRepOffsetAPI_ThruSections loft(Standard_True,Standard_False,1.0e-6);
  for(size_t s=0;s<section_count;s++){
   BRepBuilderAPI_MakePolygon polygon;
   for(size_t p=0;p<points_per_section;p++){
    const size_t k=(s*points_per_section+p)*3;const double x=sections[k],y=sections[k+1],z=sections[k+2];
    if(!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(z))return AETHER_OCCT_INVALID_ARGUMENT;
    polygon.Add(gp_Pnt(x,y,z));
   }
   polygon.Close();if(!polygon.IsDone())return AETHER_OCCT_KERNEL_FAILURE;loft.AddWire(polygon.Wire());
  }
  loft.Build();if(!loft.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(loft.Shape(),out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_boolean(const AetherShape* a,const AetherShape* b,int op,AetherShape** out){
 if(!a||!b||!out)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 try{
  if(op==0){BRepAlgoAPI_Fuse x(a->value,b->value);x.Build();if(!x.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(x.Shape(),out);}
  if(op==1){BRepAlgoAPI_Cut x(a->value,b->value);x.Build();if(!x.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(x.Shape(),out);}
  if(op==2){BRepAlgoAPI_Common x(a->value,b->value);x.Build();if(!x.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(x.Shape(),out);}
  return AETHER_OCCT_INVALID_ARGUMENT;
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_fillet_all_edges(const AetherShape* s,double r,AetherShape** out){
 if(!s||!out||!positive(r))return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{BRepFilletAPI_MakeFillet f(s->value);for(TopExp_Explorer e(s->value,TopAbs_EDGE);e.More();e.Next())f.Add(r,TopoDS::Edge(e.Current()));f.Build();if(!f.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(f.Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_chamfer_all_edges(const AetherShape* s,double d,AetherShape** out){
 if(!s||!out||!positive(d))return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{BRepFilletAPI_MakeChamfer c(s->value);for(TopExp_Explorer e(s->value,TopAbs_EDGE);e.More();e.Next())c.Add(d,TopoDS::Edge(e.Current()));c.Build();if(!c.IsDone())return AETHER_OCCT_KERNEL_FAILURE;return wrap_shape(c.Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_tessellate(const AetherShape* s,double linear,double angular,double** out_v,size_t* out_vn,uint32_t** out_t,size_t* out_tn){
 if(!s||!out_v||!out_vn||!out_t||!out_tn||!positive(linear)||!positive(angular))return AETHER_OCCT_INVALID_ARGUMENT;
 *out_v=nullptr;*out_vn=0;*out_t=nullptr;*out_tn=0;
 try{
  BRepMesh_IncrementalMesh mesher(s->value,linear,Standard_False,angular,Standard_True);mesher.Perform();
  if(!mesher.IsDone())return AETHER_OCCT_KERNEL_FAILURE;
  std::vector<double> vertices;std::vector<uint32_t> triangles;
  for(TopExp_Explorer ex(s->value,TopAbs_FACE);ex.More();ex.Next()){
   const TopoDS_Face face=TopoDS::Face(ex.Current());TopLoc_Location location;
   Handle(Poly_Triangulation) tri=BRep_Tool::Triangulation(face,location);if(tri.IsNull())continue;
   const uint32_t offset=static_cast<uint32_t>(vertices.size()/3);
   for(Standard_Integer i=1;i<=tri->NbNodes();++i){const gp_Pnt p=tri->Node(i).Transformed(location.Transformation());vertices.push_back(p.X());vertices.push_back(p.Y());vertices.push_back(p.Z());}
   for(Standard_Integer i=1;i<=tri->NbTriangles();++i){Standard_Integer a,b,c;tri->Triangle(i).Get(a,b,c);if(face.Orientation()==TopAbs_REVERSED)std::swap(b,c);triangles.push_back(offset+static_cast<uint32_t>(a-1));triangles.push_back(offset+static_cast<uint32_t>(b-1));triangles.push_back(offset+static_cast<uint32_t>(c-1));}
  }
  if(vertices.empty()||triangles.empty())return AETHER_OCCT_KERNEL_FAILURE;
  auto* v=new(std::nothrow) double[vertices.size()];auto* t=new(std::nothrow) uint32_t[triangles.size()];
  if(!v||!t){delete[]v;delete[]t;return AETHER_OCCT_KERNEL_FAILURE;}
  std::copy(vertices.begin(),vertices.end(),v);std::copy(triangles.begin(),triangles.end(),t);
  *out_v=v;*out_vn=vertices.size()/3;*out_t=t;*out_tn=triangles.size()/3;return AETHER_OCCT_OK;
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" void aether_free_vertices(double* buffer){delete[] buffer;}
extern "C" void aether_free_triangles(uint32_t* buffer){delete[] buffer;}
extern "C" AetherOcctStatus aether_shape_volume(const AetherShape* s,double* out){
 if(!s||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=0.0;
 try{GProp_GProps p;BRepGProp::VolumeProperties(s->value,p);double v=p.Mass();if(!std::isfinite(v))return AETHER_OCCT_KERNEL_FAILURE;*out=v;return AETHER_OCCT_OK;}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_is_valid(const AetherShape* s,int* out){
 if(!s||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=0;
 try{*out=BRepCheck_Analyzer(s->value).IsValid()?1:0;return AETHER_OCCT_OK;}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_export_step(const AetherShape* s,const char* path){
 if(!s||!path||!path[0])return AETHER_OCCT_INVALID_ARGUMENT;
 try{STEPControl_Writer w;if(w.Transfer(s->value,STEPControl_AsIs)!=IFSelect_RetDone)return AETHER_OCCT_IO_FAILURE;return w.Write(path)==IFSelect_RetDone?AETHER_OCCT_OK:AETHER_OCCT_IO_FAILURE;}catch(...){return AETHER_OCCT_IO_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_import_step(const char* path,AetherShape** out){
 if(!path||!path[0]||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{STEPControl_Reader r;if(r.ReadFile(path)!=IFSelect_RetDone)return AETHER_OCCT_IO_FAILURE;if(r.TransferRoots()==0)return AETHER_OCCT_IO_FAILURE;return wrap_shape(r.OneShape(),out);}catch(...){return AETHER_OCCT_IO_FAILURE;}
}
extern "C" void aether_shape_destroy(AetherShape* s){delete s;}
