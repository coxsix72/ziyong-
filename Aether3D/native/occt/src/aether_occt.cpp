#define AETHER_OCCT_BUILD
#include "aether_occt.h"
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepGProp.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <gp_Trsf.hxx>
#include <gp_Vec.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRep_Tool.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <GProp_GProps.hxx>
#include <Geom_BSplineSurface.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <TColgp_Array2OfPnt.hxx>
#include <TColStd_Array1OfReal.hxx>
#include <TColStd_Array1OfInteger.hxx>
#include <TColStd_Array2OfReal.hxx>
#include <TopExp_Explorer.hxx>
#include <TopExp.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <gp_Ax1.hxx>
#include <gp_Dir.hxx>
#include <Poly_Triangulation.hxx>
#include <TopLoc_Location.hxx>
#include <TopAbs_Orientation.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Shape.hxx>
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <new>
#include <map>
#include <tuple>
#include <vector>
struct AetherShape { TopoDS_Shape value; };
namespace {
bool positive(double x){return std::isfinite(x)&&x>0.0;}
AetherOcctStatus wrap_shape(const TopoDS_Shape& s,AetherShape** out){
 if(out==nullptr)return AETHER_OCCT_INVALID_ARGUMENT; *out=nullptr;
 if(s.IsNull())return AETHER_OCCT_KERNEL_FAILURE;
 auto* p=new(std::nothrow) AetherShape{s}; if(!p)return AETHER_OCCT_KERNEL_FAILURE;
 *out=p; return AETHER_OCCT_OK;
}
}
extern "C" AetherOcctStatus aether_shape_make_box(double x,double y,double z,AetherShape** out){
 if(!positive(x)||!positive(y)||!positive(z)||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeBox(x,y,z).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_cylinder(double r,double h,AetherShape** out){
 if(!positive(r)||!positive(h)||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeCylinder(r,h).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_sphere(double r,AetherShape** out){
 if(!positive(r)||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeSphere(r).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_cone(double r1,double r2,double h,AetherShape** out){
 if(!std::isfinite(r1)||!std::isfinite(r2)||r1<0||r2<0||(r1==0&&r2==0)||!positive(h)||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeCone(r1,r2,h).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_torus(double major,double minor,AetherShape** out){
 if(!positive(major)||!positive(minor)||minor>=major||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{return wrap_shape(BRepPrimAPI_MakeTorus(major,minor).Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_make_bspline_surface(const double* xyz,const double* weights,uint32_t nu,uint32_t nv,uint32_t du,uint32_t dv,AetherShape** out){
 if(!xyz||!out||nu<2||nv<2||du<1||dv<1||du>=nu||dv>=nv||nu>256||nv>256)return AETHER_OCCT_INVALID_ARGUMENT;
 try{
  TColgp_Array2OfPnt poles(1,(Standard_Integer)nu,1,(Standard_Integer)nv);
  TColStd_Array2OfReal pole_weights(1,(Standard_Integer)nu,1,(Standard_Integer)nv);
  for(uint32_t u=0;u<nu;++u)for(uint32_t v=0;v<nv;++v){
   const size_t i=((size_t)u*nv+v)*3; double x=xyz[i],y=xyz[i+1],z=xyz[i+2];
   if(!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(z))return AETHER_OCCT_INVALID_ARGUMENT;
   const double weight=weights?weights[(size_t)u*nv+v]:1.0;if(!std::isfinite(weight)||weight<=0.0)return AETHER_OCCT_INVALID_ARGUMENT;
   poles.SetValue((Standard_Integer)u+1,(Standard_Integer)v+1,gp_Pnt(x,y,z));pole_weights.SetValue((Standard_Integer)u+1,(Standard_Integer)v+1,weight);
  }
  auto make_knots=[](uint32_t n,uint32_t degree,TColStd_Array1OfReal& knots,TColStd_Array1OfInteger& mults){
   const uint32_t internal=n-degree-1; Standard_Integer idx=1;
   knots.SetValue(idx,0.0); mults.SetValue(idx++, (Standard_Integer)degree+1);
   for(uint32_t k=1;k<=internal;++k){knots.SetValue(idx,(double)k/(internal+1));mults.SetValue(idx++,1);}
   knots.SetValue(idx,1.0);mults.SetValue(idx,(Standard_Integer)degree+1);
  };
  const uint32_t ku=nu-du+1,kv=nv-dv+1;
  TColStd_Array1OfReal knots_u(1,(Standard_Integer)ku),knots_v(1,(Standard_Integer)kv);
  TColStd_Array1OfInteger mults_u(1,(Standard_Integer)ku),mults_v(1,(Standard_Integer)kv);
  make_knots(nu,du,knots_u,mults_u); make_knots(nv,dv,knots_v,mults_v);
  Handle(Geom_BSplineSurface) surface=new Geom_BSplineSurface(poles,pole_weights,knots_u,knots_v,mults_u,mults_v,(Standard_Integer)du,(Standard_Integer)dv,Standard_False,Standard_False);
  TopoDS_Shape face=BRepBuilderAPI_MakeFace(surface,1.0e-7).Shape();
  return wrap_shape(face,out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_translate(const AetherShape* shape,double dx,double dy,double dz,AetherShape** out){
 if(!shape||!out||!std::isfinite(dx)||!std::isfinite(dy)||!std::isfinite(dz))return AETHER_OCCT_INVALID_ARGUMENT;
 try{gp_Trsf transform;transform.SetTranslation(gp_Vec(dx,dy,dz));BRepBuilderAPI_Transform moved(shape->value,transform,Standard_True);return wrap_shape(moved.Shape(),out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_boolean(const AetherShape* a,const AetherShape* b,int op,AetherShape** out){
 if(!a||!b||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{TopoDS_Shape result;
  if(op==0){BRepAlgoAPI_Fuse f(a->value,b->value);f.Build();if(!f.IsDone())return AETHER_OCCT_KERNEL_FAILURE;result=f.Shape();}
  else if(op==1){BRepAlgoAPI_Cut c(a->value,b->value);c.Build();if(!c.IsDone())return AETHER_OCCT_KERNEL_FAILURE;result=c.Shape();}
  else if(op==2){BRepAlgoAPI_Common c(a->value,b->value);c.Build();if(!c.IsDone())return AETHER_OCCT_KERNEL_FAILURE;result=c.Shape();}
  else return AETHER_OCCT_INVALID_ARGUMENT;
  if(!BRepCheck_Analyzer(result).IsValid())return AETHER_OCCT_INVALID_TOPOLOGY;
  return wrap_shape(result,out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_fillet(const AetherShape* shape,double radius,AetherShape** out){
 if(!shape||!out||!positive(radius))return AETHER_OCCT_INVALID_ARGUMENT;
 try{BRepFilletAPI_MakeFillet fillet(shape->value);TopExp_Explorer it(shape->value,TopAbs_EDGE);
  for(;it.More();it.Next())fillet.Add(radius,TopoDS::Edge(it.Current()));
  fillet.Build();if(!fillet.IsDone())return AETHER_OCCT_KERNEL_FAILURE;
  TopoDS_Shape result=fillet.Shape();if(!BRepCheck_Analyzer(result).IsValid())return AETHER_OCCT_INVALID_TOPOLOGY;
  return wrap_shape(result,out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_chamfer(const AetherShape* shape,double distance,AetherShape** out){
 if(!shape||!out||!positive(distance))return AETHER_OCCT_INVALID_ARGUMENT;
 try{TopTools_IndexedDataMapOfShapeListOfShape edge_faces;TopExp::MapShapesAndAncestors(shape->value,TopAbs_EDGE,TopAbs_FACE,edge_faces);
  BRepFilletAPI_MakeChamfer chamfer(shape->value);
  for(Standard_Integer i=1;i<=edge_faces.Extent();++i){const TopTools_ListOfShape& faces=edge_faces.FindFromIndex(i);if(faces.IsEmpty())continue;chamfer.Add(distance,TopoDS::Edge(edge_faces.FindKey(i)),TopoDS::Face(faces.First()));}
  chamfer.Build();if(!chamfer.IsDone())return AETHER_OCCT_KERNEL_FAILURE;TopoDS_Shape result=chamfer.Shape();
  if(!BRepCheck_Analyzer(result).IsValid())return AETHER_OCCT_INVALID_TOPOLOGY;return wrap_shape(result,out);
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_extrude(const AetherShape* shape,double dx,double dy,double dz,AetherShape** out){
 if(!shape||!out||!std::isfinite(dx)||!std::isfinite(dy)||!std::isfinite(dz)||(dx==0&&dy==0&&dz==0))return AETHER_OCCT_INVALID_ARGUMENT;
 try{BRepPrimAPI_MakePrism prism(shape->value,gp_Vec(dx,dy,dz),Standard_True);prism.Build();if(!prism.IsDone())return AETHER_OCCT_KERNEL_FAILURE;TopoDS_Shape result=prism.Shape();if(!BRepCheck_Analyzer(result).IsValid())return AETHER_OCCT_INVALID_TOPOLOGY;return wrap_shape(result,out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_revolve(const AetherShape* shape,double ox,double oy,double oz,double ax,double ay,double az,double angle,AetherShape** out){
 if(!shape||!out||!std::isfinite(ox)||!std::isfinite(oy)||!std::isfinite(oz)||!std::isfinite(ax)||!std::isfinite(ay)||!std::isfinite(az)||!std::isfinite(angle)||(ax==0&&ay==0&&az==0)||angle==0||std::abs(angle)>6.283185307179586)return AETHER_OCCT_INVALID_ARGUMENT;
 try{BRepPrimAPI_MakeRevol revol(shape->value,gp_Ax1(gp_Pnt(ox,oy,oz),gp_Dir(ax,ay,az)),angle,Standard_True);revol.Build();if(!revol.IsDone())return AETHER_OCCT_KERNEL_FAILURE;TopoDS_Shape result=revol.Shape();if(!BRepCheck_Analyzer(result).IsValid())return AETHER_OCCT_INVALID_TOPOLOGY;return wrap_shape(result,out);}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}

extern "C" AetherOcctStatus aether_shape_volume(const AetherShape* s,double* out){
 if(!s||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=0;
 try{GProp_GProps p;BRepGProp::VolumeProperties(s->value,p);double v=p.Mass();if(!std::isfinite(v))return AETHER_OCCT_KERNEL_FAILURE;*out=v;return AETHER_OCCT_OK;}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_area(const AetherShape* s,double* out){
 if(!s||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=0;
 try{GProp_GProps p;BRepGProp::SurfaceProperties(s->value,p);double v=p.Mass();if(!std::isfinite(v))return AETHER_OCCT_KERNEL_FAILURE;*out=v;return AETHER_OCCT_OK;}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_is_valid(const AetherShape* s,int* out){
 if(!s||!out)return AETHER_OCCT_INVALID_ARGUMENT;
 try{*out=BRepCheck_Analyzer(s->value).IsValid()?1:0;return AETHER_OCCT_OK;}catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_export_step(const AetherShape* s,const char* path){
 if(!s||!path||!*path)return AETHER_OCCT_INVALID_ARGUMENT;
 try{STEPControl_Writer w;if(w.Transfer(s->value,STEPControl_AsIs)!=IFSelect_RetDone)return AETHER_OCCT_IO_FAILURE;return w.Write(path)==IFSelect_RetDone?AETHER_OCCT_OK:AETHER_OCCT_IO_FAILURE;}catch(...){return AETHER_OCCT_IO_FAILURE;}
}
extern "C" AetherOcctStatus aether_shape_import_step(const char* path,AetherShape** out){
 if(!path||!*path||!out)return AETHER_OCCT_INVALID_ARGUMENT;*out=nullptr;
 try{STEPControl_Reader r;if(r.ReadFile(path)!=IFSelect_RetDone)return AETHER_OCCT_IO_FAILURE;if(r.TransferRoots()<=0)return AETHER_OCCT_IO_FAILURE;TopoDS_Shape s=r.OneShape();if(s.IsNull())return AETHER_OCCT_IO_FAILURE;return wrap_shape(s,out);}catch(...){return AETHER_OCCT_IO_FAILURE;}
}

extern "C" AetherOcctStatus aether_shape_triangulate(const AetherShape* shape,double** xyz,uint32_t* vertex_count,uint32_t** triangles,uint32_t* triangle_count){
 if(!shape||!xyz||!vertex_count||!triangles||!triangle_count)return AETHER_OCCT_INVALID_ARGUMENT;
 *xyz=nullptr;*triangles=nullptr;*vertex_count=0;*triangle_count=0;
 try{
  BRepMesh_IncrementalMesh mesher(shape->value,0.15,Standard_False,0.35,Standard_True);mesher.Perform();
  std::vector<double> points;std::vector<uint32_t> indices;
  std::map<std::tuple<int64_t,int64_t,int64_t>,uint32_t> welded;
  constexpr double weld_scale=1.0e8;
  for(TopExp_Explorer ex(shape->value,TopAbs_FACE);ex.More();ex.Next()){
   TopoDS_Face face=TopoDS::Face(ex.Current());TopLoc_Location location;
   Handle(Poly_Triangulation) tri=BRep_Tool::Triangulation(face,location);
   if(tri.IsNull())continue;
   std::vector<uint32_t> local((size_t)tri->NbNodes()+1);
   for(Standard_Integer i=1;i<=tri->NbNodes();++i){
    gp_Pnt p=tri->Node(i).Transformed(location.Transformation());
    auto key=std::make_tuple((int64_t)std::llround(p.X()*weld_scale),(int64_t)std::llround(p.Y()*weld_scale),(int64_t)std::llround(p.Z()*weld_scale));
    auto found=welded.find(key);
    if(found==welded.end()){
     const uint32_t index=(uint32_t)(points.size()/3);
     points.push_back(p.X());points.push_back(p.Y());points.push_back(p.Z());
     found=welded.emplace(key,index).first;
    }
    local[(size_t)i]=found->second;
   }
   for(Standard_Integer i=1;i<=tri->NbTriangles();++i){
    Standard_Integer a,b,c;tri->Triangle(i).Get(a,b,c);
    if(face.Orientation()==TopAbs_REVERSED)std::swap(b,c);
    indices.push_back(local[(size_t)a]);indices.push_back(local[(size_t)b]);indices.push_back(local[(size_t)c]);
   }
  }
  if(points.empty()||indices.empty())return AETHER_OCCT_KERNEL_FAILURE;
  double* p=(double*)std::malloc(points.size()*sizeof(double));
  uint32_t* t=(uint32_t*)std::malloc(indices.size()*sizeof(uint32_t));
  if(!p||!t){std::free(p);std::free(t);return AETHER_OCCT_KERNEL_FAILURE;}
  std::copy(points.begin(),points.end(),p);std::copy(indices.begin(),indices.end(),t);
  *xyz=p;*vertex_count=(uint32_t)(points.size()/3);*triangles=t;*triangle_count=(uint32_t)(indices.size()/3);
  return AETHER_OCCT_OK;
 }catch(...){return AETHER_OCCT_KERNEL_FAILURE;}
}
extern "C" void aether_shape_free_buffer(void* buffer){std::free(buffer);}

extern "C" void aether_shape_destroy(AetherShape* s){delete s;}
