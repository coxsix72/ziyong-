//! Numerical 2D sketch constraint solver (Levenberg-Marquardt least squares).

/// A two-dimensional sketch point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 { pub x:f64, pub y:f64 }
impl Point2 { pub const fn new(x:f64,y:f64)->Self{Self{x,y}} }

/// Geometric constraints supported by the sketch solver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SketchConstraint {
    Coincident{a:usize,b:usize},
    Horizontal{a:usize,b:usize},
    Vertical{a:usize,b:usize},
    Distance{a:usize,b:usize,value:f64},
    HorizontalDistance{a:usize,b:usize,value:f64},
    VerticalDistance{a:usize,b:usize,value:f64},
    Midpoint{point:usize,a:usize,b:usize},
    PointOnLine{point:usize,a:usize,b:usize},
    Collinear{a:usize,b:usize,c:usize},
    Symmetric{a:usize,b:usize,axis_a:usize,axis_b:usize},
    Fixed{point:usize,position:Point2},
    EqualLength{a:usize,b:usize,c:usize,d:usize},
    Parallel{a:usize,b:usize,c:usize,d:usize},
    Perpendicular{a:usize,b:usize,c:usize,d:usize},
    Angle{a:usize,b:usize,c:usize,d:usize,radians:f64},
}

/// Solver outcome and residual quality.
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct SolveReport { pub converged:bool,pub iterations:usize,pub residual:f64,pub degrees_of_freedom_estimate:usize }

/// Errors returned by sketch constraint solving.
#[derive(Debug,Clone,PartialEq)]
pub enum SolveError {
    InvalidPointIndex(usize),
    InvalidParameter,
    SingularSystem,
    NoConstraints,
}

/// Solves constraints in-place, retaining the best accepted point configuration.
pub fn solve_sketch(points:&mut [Point2],constraints:&[SketchConstraint],max_iterations:usize,tolerance:f64)->Result<SolveReport,SolveError>{
    if constraints.is_empty(){return Err(SolveError::NoConstraints)}
    if !tolerance.is_finite()||tolerance<=0.0||max_iterations==0{return Err(SolveError::InvalidParameter)}
    validate(points,constraints)?;
    let mut x=flatten(points);
    let mut residuals=evaluate(&x,constraints);
    let mut cost=norm(&residuals);
    let mut lambda=1.0e-3;
    let mut accepted=0;
    let mut converged=cost<=tolerance;
    for iteration in 0..max_iterations {
        if converged { return Ok(report(true,iteration,cost,points,constraints)); }
        let m=residuals.len(); let n=x.len();
        let jac=numerical_jacobian(&x,constraints,&residuals);
        let mut normal=vec![vec![0.0;n];n]; let mut gradient=vec![0.0;n];
        for i in 0..m { for j in 0..n {
            gradient[j]+=jac[i][j]*residuals[i];
            for k in 0..n { normal[j][k]+=jac[i][j]*jac[i][k]; }
        }}
        for j in 0..n { normal[j][j]+=lambda*(normal[j][j].max(1.0)); }
        for g in &mut gradient {*g = -*g;}
        let delta=solve_linear(normal,gradient)?;
        let mut candidate=x.clone();
        for j in 0..n { candidate[j]+=delta[j]; }
        let candidate_r=evaluate(&candidate,constraints);
        let candidate_cost=norm(&candidate_r);
        if candidate_cost<cost {
            let improvement=cost-candidate_cost;
            x=candidate; residuals=candidate_r; cost=candidate_cost; lambda=(lambda/3.0).max(1.0e-12); accepted+=1;
            converged=cost<=tolerance || improvement<=tolerance*0.1;
            if converged {write_back(points,&x);return Ok(report(cost<=tolerance,iteration+1,cost,points,constraints));}
        } else {
            lambda=(lambda*10.0).min(1.0e12);
            if lambda>=1.0e12 {break;}
        }
    }
    write_back(points,&x);
    let _=accepted;
    Ok(report(cost<=tolerance,max_iterations,cost,points,constraints))
}
fn report(converged:bool,iterations:usize,residual:f64,points:&[Point2],constraints:&[SketchConstraint])->SolveReport{
    let x=flatten(points);
    let values=evaluate(&x,constraints);
    let rank=matrix_rank(numerical_jacobian(&x,constraints,&values));
    SolveReport{converged,iterations,residual,degrees_of_freedom_estimate:points.len().saturating_mul(2).saturating_sub(rank)}
}
fn numerical_jacobian(x:&[f64],constraints:&[SketchConstraint],base:&[f64])->Vec<Vec<f64>>{
    let mut jac=vec![vec![0.0;x.len()];base.len()];
    for j in 0..x.len(){
        let mut shifted=x.to_vec();let step=1.0e-6*(1.0+x[j].abs());shifted[j]+=step;
        let values=evaluate(&shifted,constraints);
        for i in 0..base.len(){jac[i][j]=(values[i]-base[i])/step;}
    }
    jac
}
fn matrix_rank(mut matrix:Vec<Vec<f64>>)->usize{
    if matrix.is_empty(){return 0;}
    let rows=matrix.len();let columns=matrix[0].len();
    let scale=matrix.iter().flatten().fold(0.0_f64,|m,v|m.max(v.abs()));
    let tolerance=(scale*1.0e-9).max(1.0e-12);
    let mut rank=0;
    for column in 0..columns{
        let Some(pivot)=(rank..rows).max_by(|&a,&b|matrix[a][column].abs().total_cmp(&matrix[b][column].abs())) else {break};
        if matrix[pivot][column].abs()<=tolerance{continue;}
        matrix.swap(rank,pivot);
        let divisor=matrix[rank][column];
        for j in column..columns{matrix[rank][j]/=divisor;}
        for i in rank+1..rows{
            let factor=matrix[i][column];
            for j in column..columns{matrix[i][j]-=factor*matrix[rank][j];}
        }
        rank+=1;
        if rank==rows{break;}
    }
    rank
}
fn validate(points:&[Point2],cs:&[SketchConstraint])->Result<(),SolveError>{
    for p in points {if !p.x.is_finite()||!p.y.is_finite(){return Err(SolveError::InvalidParameter)}}
    let check=|i:usize|if i<points.len(){Ok(())}else{Err(SolveError::InvalidPointIndex(i))};
    for c in cs {match *c{
        SketchConstraint::Coincident{a,b}|SketchConstraint::Horizontal{a,b}|SketchConstraint::Vertical{a,b}|SketchConstraint::Distance{a,b,..}|SketchConstraint::HorizontalDistance{a,b,..}|SketchConstraint::VerticalDistance{a,b,..}=>{check(a)?;check(b)?;},
        SketchConstraint::Midpoint{point,a,b}|SketchConstraint::PointOnLine{point,a,b}=>{check(point)?;check(a)?;check(b)?;},
        SketchConstraint::Collinear{a,b,c}=>{check(a)?;check(b)?;check(c)?;},
        SketchConstraint::Symmetric{a,b,axis_a,axis_b}=>{check(a)?;check(b)?;check(axis_a)?;check(axis_b)?;},
        SketchConstraint::Fixed{point,..}=>check(point)?,
        SketchConstraint::EqualLength{a,b,c,d}|SketchConstraint::Parallel{a,b,c,d}|SketchConstraint::Perpendicular{a,b,c,d}|SketchConstraint::Angle{a,b,c,d,..}=>{check(a)?;check(b)?;check(c)?;check(d)?;}
    }}
    for c in cs {match c{
        SketchConstraint::Distance{value,..} if !value.is_finite()||*value<0.0=>return Err(SolveError::InvalidParameter),
        SketchConstraint::HorizontalDistance{value,..}|SketchConstraint::VerticalDistance{value,..} if !value.is_finite()=>return Err(SolveError::InvalidParameter),
        SketchConstraint::Fixed{position,..} if !position.x.is_finite()||!position.y.is_finite()=>return Err(SolveError::InvalidParameter),
        SketchConstraint::Angle{radians,..} if !radians.is_finite()=>return Err(SolveError::InvalidParameter),
        _=>{}
    }}
    Ok(())
}
fn flatten(p:&[Point2])->Vec<f64>{p.iter().flat_map(|v|[v.x,v.y]).collect()}
fn write_back(p:&mut[Point2],x:&[f64]){for(i,v)in p.iter_mut().enumerate(){v.x=x[2*i];v.y=x[2*i+1];}}
fn norm(r:&[f64])->f64{r.iter().map(|v|v*v).sum::<f64>().sqrt()}
fn evaluate(x:&[f64],cs:&[SketchConstraint])->Vec<f64>{
    let point=|i:usize|Point2{x:x[2*i],y:x[2*i+1]};
    let mut r=Vec::new();
    for c in cs {match *c{
        SketchConstraint::Coincident{a,b}=>{let(p,q)=(point(a),point(b));r.extend([p.x-q.x,p.y-q.y]);}
        SketchConstraint::Horizontal{a,b}=>r.push(point(a).y-point(b).y),
        SketchConstraint::Vertical{a,b}=>r.push(point(a).x-point(b).x),
        SketchConstraint::Distance{a,b,value}=>{let(p,q)=(point(a),point(b));r.push(((p.x-q.x).powi(2)+(p.y-q.y).powi(2)).sqrt()-value);}
        SketchConstraint::HorizontalDistance{a,b,value}=>r.push(point(b).x-point(a).x-value),
        SketchConstraint::VerticalDistance{a,b,value}=>r.push(point(b).y-point(a).y-value),
        SketchConstraint::Midpoint{point:i,a,b}=>{let(p,u,v)=(point(i),point(a),point(b));r.extend([p.x-(u.x+v.x)*0.5,p.y-(u.y+v.y)*0.5]);}
        SketchConstraint::PointOnLine{point:i,a,b}=>{let(p,u,v)=(point(i),point(a),point(b));let d=sub(v,u);r.push(cross(sub(p,u),d)/length(d).max(1.0e-12));}
        SketchConstraint::Collinear{a,b,c}=>{let(p,q,t)=(point(a),point(b),point(c));let d=sub(q,p);r.push(cross(d,sub(t,p))/length(d).max(1.0e-12));}
        SketchConstraint::Symmetric{a,b,axis_a,axis_b}=>{let(p,q,o,e)=(point(a),point(b),point(axis_a),point(axis_b));let d=sub(e,o);let den=dot(d,d).max(1.0e-12);let projection=Point2::new(o.x+d.x*dot(sub(p,o),d)/den,o.y+d.y*dot(sub(p,o),d)/den);let reflected=Point2::new(2.0*projection.x-p.x,2.0*projection.y-p.y);r.extend([q.x-reflected.x,q.y-reflected.y]);}
        SketchConstraint::Fixed{point:i,position}=>{let p=point(i);r.extend([p.x-position.x,p.y-position.y]);}
        SketchConstraint::EqualLength{a,b,c,d}=>r.push(length(sub(point(b),point(a)))-length(sub(point(d),point(c)))),
        SketchConstraint::Parallel{a,b,c,d}=>{let(u,v)=(sub(point(b),point(a)),sub(point(d),point(c)));r.push(cross(u,v)/(length(u)*length(v)).max(1.0e-12));}
        SketchConstraint::Perpendicular{a,b,c,d}=>{let(u,v)=(sub(point(b),point(a)),sub(point(d),point(c)));r.push(dot(u,v)/(length(u)*length(v)).max(1.0e-12));}
        SketchConstraint::Angle{a,b,c,d,radians}=>{let(u,v)=(sub(point(b),point(a)),sub(point(d),point(c)));let angle=cross(u,v).atan2(dot(u,v));r.push(wrap_angle(angle-radians));}
    }}
    r
}
fn sub(a:Point2,b:Point2)->Point2{Point2::new(a.x-b.x,a.y-b.y)}
fn dot(a:Point2,b:Point2)->f64{a.x*b.x+a.y*b.y}
fn cross(a:Point2,b:Point2)->f64{a.x*b.y-a.y*b.x}
fn length(a:Point2)->f64{dot(a,a).sqrt()}
fn wrap_angle(a:f64)->f64{(a+std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)-std::f64::consts::PI}
fn solve_linear(mut a:Vec<Vec<f64>>,mut b:Vec<f64>)->Result<Vec<f64>,SolveError>{
    let n=b.len();
    for col in 0..n {
        let pivot=(col..n).max_by(|&i,&j|a[i][col].abs().total_cmp(&a[j][col].abs())).ok_or(SolveError::SingularSystem)?;
        if a[pivot][col].abs()<1.0e-18{return Err(SolveError::SingularSystem)}
        a.swap(col,pivot);b.swap(col,pivot);
        let d=a[col][col];for j in col..n{a[col][j]/=d;}b[col]/=d;
        for i in 0..n{if i!=col{let factor=a[i][col];for j in col..n{a[i][j]-=factor*a[col][j];}b[i]-=factor*b[col];}}
    }
    Ok(b)
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn solves_rectangle_constraints(){
  let mut p=[Point2::new(0.3,0.2),Point2::new(4.2,0.1),Point2::new(4.0,2.8),Point2::new(-0.1,3.1)];
  let cs=[
   SketchConstraint::Fixed{point:0,position:Point2::new(0.0,0.0)},
   SketchConstraint::Horizontal{a:0,b:1},SketchConstraint::Vertical{a:1,b:2},
   SketchConstraint::Horizontal{a:2,b:3},SketchConstraint::Vertical{a:3,b:0},
   SketchConstraint::Distance{a:0,b:1,value:4.0},
   SketchConstraint::Distance{a:1,b:2,value:3.0},
  ];
  let result=solve_sketch(&mut p,&cs,150,1.0e-7).expect("solver");
  assert!(result.converged,"{result:?}");
  assert!((p[1].x-4.0).abs()<1.0e-4);
  assert!((p[2].y-3.0).abs()<1.0e-4);
  assert_eq!(result.degrees_of_freedom_estimate,0);
 }

 #[test]fn solves_point_symmetry_about_a_sketch_axis(){
  let mut p=[Point2::new(2.0,2.0),Point2::new(0.3,1.7),Point2::new(0.0,0.0),Point2::new(0.0,5.0)];
  let cs=[
   SketchConstraint::Fixed{point:0,position:Point2::new(2.0,2.0)},
   SketchConstraint::Fixed{point:2,position:Point2::new(0.0,0.0)},
   SketchConstraint::Fixed{point:3,position:Point2::new(0.0,5.0)},
   SketchConstraint::Symmetric{a:0,b:1,axis_a:2,axis_b:3},
  ];
  let result=solve_sketch(&mut p,&cs,120,1.0e-8).expect("symmetry solve");
  assert!(result.converged,"{result:?}");
  assert!((p[1].x+2.0).abs()<1.0e-5);
  assert!((p[1].y-2.0).abs()<1.0e-5);
  assert_eq!(result.degrees_of_freedom_estimate,0);
 }
 #[test]fn midpoint_and_point_on_line_constraints_are_supported(){
  let mut p=[Point2::new(0.0,0.0),Point2::new(4.0,0.0),Point2::new(2.4,1.0)];
  let cs=[
   SketchConstraint::Fixed{point:0,position:Point2::new(0.0,0.0)},
   SketchConstraint::Fixed{point:1,position:Point2::new(4.0,0.0)},
   SketchConstraint::Midpoint{point:2,a:0,b:1},
   SketchConstraint::PointOnLine{point:2,a:0,b:1},
  ];
  let result=solve_sketch(&mut p,&cs,80,1.0e-8).expect("midpoint solve");
  assert!(result.converged,"{result:?}");
  assert!((p[2].x-2.0).abs()<1.0e-5);
  assert!(p[2].y.abs()<1.0e-5);
 }
 #[test]fn rejects_bad_point_indices(){let mut p=[Point2::new(0.0,0.0)];assert_eq!(solve_sketch(&mut p,&[SketchConstraint::Horizontal{a:0,b:2}],10,1e-6),Err(SolveError::InvalidPointIndex(2)));}
}
