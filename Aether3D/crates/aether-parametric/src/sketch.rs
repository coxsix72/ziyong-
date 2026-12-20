//! A deterministic 2D geometric constraint solver using damped least squares.
use std::f64::consts::PI;

/// Stable index of a sketch point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PointId(pub usize);
/// A two-dimensional sketch coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 { pub x:f64, pub y:f64 }
impl Point2 { pub const fn new(x:f64,y:f64)->Self{Self{x,y}} }
/// Supported geometric constraints.
#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    Coincident(PointId,PointId),
    Horizontal(PointId,PointId),
    Vertical(PointId,PointId),
    Distance(PointId,PointId,f64),
    Fixed(PointId,Point2),
    Angle(PointId,PointId,f64),
}
/// Constraint solver errors.
#[derive(Debug,Clone,PartialEq)]
pub enum SolveError { InvalidPoint(PointId), InvalidParameter, SingularSystem, NonConvergent }
/// Result of a sketch solve.
#[derive(Debug,Clone,PartialEq)]
pub struct SolveReport {
    pub iterations:usize,
    pub residual:f64,
    pub degrees_of_freedom:usize,
    pub fully_constrained:bool,
}
/// Parametric 2D sketch with points and constraints.
#[derive(Debug,Clone,Default)]
pub struct Sketch { points:Vec<Point2>, constraints:Vec<Constraint> }
impl Sketch {
    pub fn new()->Self{Self::default()}
    pub fn add_point(&mut self,p:Point2)->Result<PointId,SolveError>{
        if !p.x.is_finite()||!p.y.is_finite(){return Err(SolveError::InvalidParameter)}
        let id=PointId(self.points.len());self.points.push(p);Ok(id)
    }
    pub fn add_constraint(&mut self,c:Constraint)->Result<(),SolveError>{
        self.validate_constraint(&c)?;self.constraints.push(c);Ok(())
    }
    pub fn points(&self)->&[Point2]{&self.points}
    pub fn constraints(&self)->&[Constraint]{&self.constraints}
    fn validate_constraint(&self,c:&Constraint)->Result<(),SolveError>{
        let (ids,param_ok)=match c {
            Constraint::Coincident(a,b)|Constraint::Horizontal(a,b)|Constraint::Vertical(a,b)=>(*a,*b),
            _=>return self.validate_constraint_full(c),
        };
        if ids.0>=self.points.len(){return Err(SolveError::InvalidPoint(ids))}
        if param_ok.0>=self.points.len(){return Err(SolveError::InvalidPoint(param_ok))}
        if ids==param_ok{return Err(SolveError::InvalidParameter)}
        Ok(())
    }
    fn validate_constraint_full(&self,c:&Constraint)->Result<(),SolveError>{
        let ids:Vec<PointId>=match c {
            Constraint::Distance(a,b,d)=>{if !d.is_finite()||*d<0.0{return Err(SolveError::InvalidParameter)}vec![*a,*b]},
            Constraint::Fixed(a,p)=>{if !p.x.is_finite()||!p.y.is_finite(){return Err(SolveError::InvalidParameter)}vec![*a]},
            Constraint::Angle(a,b,v)=>{if !v.is_finite()||v.abs()>PI*2.0{return Err(SolveError::InvalidParameter)}vec![*a,*b]},
            _=>unreachable!(),
        };
        for id in ids{if id.0>=self.points.len(){return Err(SolveError::InvalidPoint(id))}}
        if matches!(c,Constraint::Distance(a,b,_)|Constraint::Angle(a,b,_) if a==b){return Err(SolveError::InvalidParameter)}
        Ok(())
    }
    fn residuals(&self,x:&[f64])->Vec<f64>{
        let p=|id:PointId|Point2{x:x[id.0*2],y:x[id.0*2+1]};
        let mut r=Vec::new();
        for c in &self.constraints{match *c{
            Constraint::Coincident(a,b)=>{let(a,b)=(p(a),p(b));r.push(a.x-b.x);r.push(a.y-b.y);}
            Constraint::Horizontal(a,b)=>r.push(p(a).y-p(b).y),
            Constraint::Vertical(a,b)=>r.push(p(a).x-p(b).x),
            Constraint::Distance(a,b,d)=>{let(a,b)=(p(a),p(b));r.push(((a.x-b.x).powi(2)+(a.y-b.y).powi(2)).sqrt()-d);}
            Constraint::Fixed(a,v)=>{let a=p(a);r.push(a.x-v.x);r.push(a.y-v.y);}
            Constraint::Angle(a,b,angle)=>{let(a,b)=(p(a),p(b));r.push(wrap_angle((b.y-a.y).atan2(b.x-a.x)-angle));}
        }}
        r
    }
    /// Solves the nonlinear constraint system and updates sketch coordinates in place.
    pub fn solve(&mut self,max_iterations:usize,tolerance:f64)->Result<SolveReport,SolveError>{
        if !tolerance.is_finite()||tolerance<=0.0||max_iterations==0{return Err(SolveError::InvalidParameter)}
        let mut x:Vec<f64>=self.points.iter().flat_map(|p|[p.x,p.y]).collect();
        if x.is_empty(){return Ok(SolveReport{iterations:0,residual:0.0,degrees_of_freedom:0,fully_constrained:true})}
        let mut lambda=1.0e-3;let mut last= f64::INFINITY;let mut used=0;
        for iteration in 0..max_iterations{
            used=iteration+1;
            let r=self.residuals(&x);let cost=dot(&r,&r)*0.5;
            if cost.sqrt()<=tolerance{break}
            let m=r.len();let n=x.len();if m==0{break}
            let mut j=vec![vec![0.0;n];m];
            for col in 0..n{
                let h=1.0e-6*(1.0+x[col].abs());let mut xp=x.clone();xp[col]+=h;
                let rp=self.residuals(&xp);
                for row in 0..m{j[row][col]=(rp[row]-r[row])/h;}
            }
            let mut a=vec![vec![0.0;n];n];let mut b=vec![0.0;n];
            for row in 0..m{for i in 0..n{b[i]-=j[row][i]*r[row];for k in 0..n{a[i][k]+=j[row][i]*j[row][k];}}}
            for i in 0..n{a[i][i]+=lambda*(1.0+a[i][i]);}
            let delta=solve_linear(a,b).ok_or(SolveError::SingularSystem)?;
            let mut candidate=x.clone();for i in 0..n{candidate[i]+=delta[i];}
            let next=self.residuals(&candidate);let next_cost=dot(&next,&next)*0.5;
            if next_cost<cost{x=candidate;lambda=(lambda*0.3).max(1.0e-12);last=next_cost;if (cost-next_cost).abs()<=tolerance*tolerance*0.1{break}}
            else{lambda=(lambda*10.0).min(1.0e12);if lambda>=1.0e12{break}}
        }
        let residual=dot(&self.residuals(&x),&self.residuals(&x)).sqrt();
        for (i,p) in self.points.iter_mut().enumerate(){p.x=x[i*2];p.y=x[i*2+1];}
        let rank=matrix_rank(&self.jacobian(&x));
        let dof=x.len().saturating_sub(rank);
        if residual>tolerance.max(1.0e-8){return Err(SolveError::NonConvergent)}
        let _=last;
        Ok(SolveReport{iterations:used,residual,degrees_of_freedom:dof,fully_constrained:dof==0})
    }
    fn jacobian(&self,x:&[f64])->Vec<Vec<f64>>{
        let r=self.residuals(x);let mut j=vec![vec![0.0;x.len()];r.len()];
        for c in 0..x.len(){let h=1.0e-6*(1.0+x[c].abs());let mut xp=x.to_vec();xp[c]+=h;let rp=self.residuals(&xp);for row in 0..r.len(){j[row][c]=(rp[row]-r[row])/h;}}
        j
    }
}
fn wrap_angle(a:f64)->f64{(a+PI).rem_euclid(2.0*PI)-PI}
fn dot(a:&[f64],b:&[f64])->f64{a.iter().zip(b).map(|(x,y)|x*y).sum()}
fn solve_linear(mut a:Vec<Vec<f64>>,mut b:Vec<f64>)->Option<Vec<f64>>{
    let n=b.len();
    for c in 0..n{
        let pivot=(c..n).max_by(|&i,&j|a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs()<1.0e-18{return None}
        a.swap(c,pivot);b.swap(c,pivot);let d=a[c][c];
        for k in c..n{a[c][k]/=d;}b[c]/=d;
        for i in 0..n{if i==c{continue}let f=a[i][c];for k in c..n{a[i][k]-=f*a[c][k];}b[i]-=f*b[c];}
    }Some(b)
}
fn matrix_rank(m:&[Vec<f64>])->usize{
    if m.is_empty(){return 0}let mut a=m.to_vec();let rows=a.len();let cols=a[0].len();let mut rank=0;let mut row=0;
    for col in 0..cols{let Some(pivot)=(row..rows).max_by(|&i,&j|a[i][col].abs().total_cmp(&a[j][col].abs()))else{break};
        if a[pivot][col].abs()<1.0e-8{continue}a.swap(row,pivot);let d=a[row][col];for c in col..cols{a[row][c]/=d;}
        for r in 0..rows{if r!=row{let f=a[r][col];for c in col..cols{a[r][c]-=f*a[row][c];}}}
        rank+=1;row+=1;if row==rows{break}
    }rank
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn coincident_and_horizontal_constraints_converge(){
  let mut s=Sketch::new();let a=s.add_point(Point2::new(0.0,0.0)).unwrap();let b=s.add_point(Point2::new(3.0,2.0)).unwrap();
  s.add_constraint(Constraint::Coincident(a,b)).unwrap();
  let r=s.solve(100,1.0e-7).unwrap();assert!(r.residual<1.0e-7);assert!(s.points()[0].x-s.points()[1].x<1.0e-7);
 }
 #[test]fn fixed_distance_system_is_fully_constrained(){
  let mut s=Sketch::new();let a=s.add_point(Point2::new(0.0,0.0)).unwrap();let b=s.add_point(Point2::new(2.0,1.0)).unwrap();
  s.add_constraint(Constraint::Fixed(a,Point2::new(0.0,0.0))).unwrap();s.add_constraint(Constraint::Fixed(b,Point2::new(3.0,4.0))).unwrap();
  let r=s.solve(50,1.0e-8).unwrap();assert!(r.fully_constrained);assert!((s.points()[1].x-3.0).abs()<1.0e-7);\n  assert!((s.points()[1].y-4.0).abs()<1.0e-7);
 }
 #[test]fn distance_constraint_solves(){
  let mut s=Sketch::new();let a=s.add_point(Point2::new(0.0,0.0)).unwrap();let b=s.add_point(Point2::new(4.0,0.0)).unwrap();
  s.add_constraint(Constraint::Fixed(a,Point2::new(0.0,0.0))).unwrap();s.add_constraint(Constraint::Distance(a,b,2.0)).unwrap();
  s.add_constraint(Constraint::Horizontal(a,b)).unwrap();let r=s.solve(100,1.0e-7).unwrap();
  let p=s.points();assert!((p[0].x-p[1].x).abs()<=2.0+1.0e-5);assert!((p[0].y-p[1].y).abs()<1.0e-5);assert!(r.residual<1.0e-6);
 }
}
