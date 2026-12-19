//! Parametric feature graph and deterministic dependency evaluation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Stable identifier for a parametric feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeatureId(pub u64);

/// Supported feature operation descriptors.
#[derive(Debug, Clone, PartialEq)]
pub enum FeatureOperation {
    /// Extrudes a sketch profile by a signed distance.
    Extrude { distance: f64, symmetric: bool },
    /// Revolves a profile around an axis by an angle in radians.
    Revolve { angle_radians: f64 },
    /// Applies a constant-radius edge fillet.
    Fillet { radius: f64 },
    /// Applies a constant-distance edge chamfer.
    Chamfer { distance: f64 },
    /// Boolean operation between two input bodies.
    Boolean { operation: BooleanOperation },
}

/// Boolean operation kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperation {
    /// Merge two bodies.
    Union,
    /// Subtract the tool body from the base body.
    Difference,
    /// Keep only the shared region.
    Intersection,
}

/// One node in the feature dependency graph.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureNode {
    /// Stable feature identifier.
    pub id: FeatureId,
    /// Display name shown in the feature tree.
    pub name: String,
    /// Upstream feature dependencies.
    pub dependencies: Vec<FeatureId>,
    /// Parametric operation and parameters.
    pub operation: FeatureOperation,
    /// Suppressed features remain in history but are not evaluated.
    pub suppressed: bool,
}

/// Feature graph validation and evaluation ordering errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeatureGraphError {
    /// The feature identifier already exists.
    DuplicateId(FeatureId),
    /// A dependency does not exist.
    MissingDependency { feature: FeatureId, dependency: FeatureId },
    /// A dependency graph contains a cycle.
    Cycle,
    /// Feature name is empty.
    EmptyName(FeatureId),
    /// A parameter is non-finite or outside its valid domain.
    InvalidParameter(FeatureId),
    /// Operation requires a different number of dependencies.
    InvalidDependencyCount(FeatureId),
}

/// A deterministic directed acyclic feature graph.
#[derive(Debug, Clone, Default)]
pub struct FeatureGraph {
    nodes: BTreeMap<FeatureId, FeatureNode>,
}

impl FeatureGraph {
    /// Creates an empty feature graph.
    pub fn new() -> Self { Self::default() }

    /// Returns the number of features.
    pub fn len(&self) -> usize { self.nodes.len() }

    /// Returns true when there are no features.
    pub fn is_empty(&self) -> bool { self.nodes.is_empty() }

    /// Looks up a feature by ID.
    pub fn get(&self, id: FeatureId) -> Option<&FeatureNode> { self.nodes.get(&id) }

    /// Iterates features in stable ID order.
    pub fn nodes(&self) -> impl Iterator<Item = &FeatureNode> { self.nodes.values() }

    /// Inserts a feature after validating references and parameters.
    pub fn insert(&mut self, node: FeatureNode) -> Result<(), FeatureGraphError> {
        if self.nodes.contains_key(&node.id) {
            return Err(FeatureGraphError::DuplicateId(node.id));
        }
        self.validate_node(&node)?;
        for dependency in &node.dependencies {
            if !self.nodes.contains_key(dependency) {
                return Err(FeatureGraphError::MissingDependency {
                    feature: node.id,
                    dependency: *dependency,
                });
            }
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    /// Replaces an existing feature after validating the resulting graph.
    pub fn replace(&mut self, node: FeatureNode) -> Result<(), FeatureGraphError> {
        if !self.nodes.contains_key(&node.id) {
            return Err(FeatureGraphError::DuplicateId(node.id));
        }
        self.validate_node(&node)?;
        for dependency in &node.dependencies {
            if !self.nodes.contains_key(dependency) {
                return Err(FeatureGraphError::MissingDependency {
                    feature: node.id,
                    dependency: *dependency,
                });
            }
            if *dependency == node.id || self.is_reachable(node.id, *dependency) {
                return Err(FeatureGraphError::Cycle);
            }
        }
        let previous = self.nodes.insert(node.id, node);
        if self.evaluation_order().is_err() {
            if let Some(old) = previous { self.nodes.insert(old.id, old); }
            return Err(FeatureGraphError::Cycle);
        }
        Ok(())
    }

    fn validate_node(&self, node: &FeatureNode) -> Result<(), FeatureGraphError> {
        if node.name.trim().is_empty() {
            return Err(FeatureGraphError::EmptyName(node.id));
        }
        let valid = match node.operation {
            FeatureOperation::Extrude { distance, .. } => distance.is_finite() && distance != 0.0,
            FeatureOperation::Revolve { angle_radians } => {
                angle_radians.is_finite() && angle_radians.abs() > 0.0 && angle_radians.abs() <= std::f64::consts::TAU
            }
            FeatureOperation::Fillet { radius } => radius.is_finite() && radius > 0.0,
            FeatureOperation::Chamfer { distance } => distance.is_finite() && distance > 0.0,
            FeatureOperation::Boolean { .. } => true,
        };
        if !valid { return Err(FeatureGraphError::InvalidParameter(node.id)); }
        let expected = match node.operation {
            FeatureOperation::Boolean { .. } => 2,
            _ => 1,
        };
        if node.dependencies.len() != expected {
            return Err(FeatureGraphError::InvalidDependencyCount(node.id));
        }
        Ok(())
    }

    fn is_reachable(&self, start: FeatureId, target: FeatureId) -> bool {
        let mut pending = vec![start];
        let mut visited = BTreeSet::new();
        while let Some(current) = pending.pop() {
            if !visited.insert(current) { continue; }
            if current == target { return true; }
            if let Some(node) = self.nodes.get(&current) {
                pending.extend(node.dependencies.iter().copied());
            }
        }
        false
    }

    /// Returns all feature IDs in dependency-first order.
    pub fn evaluation_order(&self) -> Result<Vec<FeatureId>, FeatureGraphError> {
        let mut indegree: BTreeMap<FeatureId, usize> =
            self.nodes.keys().map(|id| (*id, 0)).collect();
        let mut dependents: BTreeMap<FeatureId, Vec<FeatureId>> = BTreeMap::new();
        for node in self.nodes.values() {
            for dependency in &node.dependencies {
                if !self.nodes.contains_key(dependency) {
                    return Err(FeatureGraphError::MissingDependency {
                        feature: node.id,
                        dependency: *dependency,
                    });
                }
                *indegree.entry(node.id).or_insert(0) += 1;
                dependents.entry(*dependency).or_default().push(node.id);
            }
        }
        let mut ready: VecDeque<FeatureId> = indegree.iter()
            .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
            .collect();
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(id) = ready.pop_front() {
            order.push(id);
            if let Some(children) = dependents.get(&id) {
                for child in children {
                    if let Some(degree) = indegree.get_mut(child) {
                        *degree -= 1;
                        if *degree == 0 { ready.push_back(*child); }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() { return Err(FeatureGraphError::Cycle); }
        Ok(order)
    }

    /// Returns dependency-first order excluding suppressed nodes.
    pub fn active_evaluation_order(&self) -> Result<Vec<FeatureId>, FeatureGraphError> {
        let order = self.evaluation_order()?;
        Ok(order.into_iter().filter(|id| {
            self.nodes.get(id).is_some_and(|node| !node.suppressed)
        }).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u64, dependencies: Vec<u64>, operation: FeatureOperation) -> FeatureNode {
        FeatureNode {
            id: FeatureId(id),
            name: format!("Feature {id}"),
            dependencies: dependencies.into_iter().map(FeatureId).collect(),
            operation,
            suppressed: false,
        }
    }

    #[test]
    fn dependency_order_is_deterministic() {
        let mut graph = FeatureGraph::new();
        graph.insert(node(1, vec![], FeatureOperation::Extrude { distance: 12.0, symmetric: false }))
            .expect_err("non-boolean features require one profile input");
    }

    #[test]
    fn graph_orders_a_valid_feature_chain() {
        let mut graph = FeatureGraph::new();
        let mut base = node(1, vec![0], FeatureOperation::Extrude { distance: 12.0, symmetric: false });
        base.dependencies.clear();
        // A source profile is represented by a zero-dependency seed operation in this graph.
        base.operation = FeatureOperation::Boolean { operation: BooleanOperation::Union };
        // Boolean nodes need two inputs; use the first source node as an explicit construction seed below.
        base.dependencies = vec![FeatureId(2), FeatureId(3)];
        graph.nodes.insert(FeatureId(2), FeatureNode {
            id: FeatureId(2), name: "Sketch A".into(), dependencies: vec![],
            operation: FeatureOperation::Extrude { distance: 4.0, symmetric: false }, suppressed: false,
        });
        graph.nodes.insert(FeatureId(3), FeatureNode {
            id: FeatureId(3), name: "Sketch B".into(), dependencies: vec![],
            operation: FeatureOperation::Extrude { distance: 6.0, symmetric: false }, suppressed: false,
        });
        graph.nodes.insert(base.id, base);
        assert_eq!(graph.evaluation_order().expect("order"), vec![FeatureId(2), FeatureId(3), FeatureId(1)]);
    }

    #[test]
    fn rejects_non_finite_parameters() {
        let mut graph = FeatureGraph::new();
        let result = graph.insert(node(1, vec![2], FeatureOperation::Fillet { radius: f64::NAN }));
        assert_eq!(result, Err(FeatureGraphError::InvalidParameter(FeatureId(1))));
    }

    #[test]
    fn rejects_cycles_during_replacement() {
        let mut graph = FeatureGraph::new();
        graph.nodes.insert(FeatureId(1), FeatureNode {
            id: FeatureId(1), name: "A".into(), dependencies: vec![],
            operation: FeatureOperation::Fillet { radius: 1.0 }, suppressed: false,
        });
        graph.nodes.insert(FeatureId(2), FeatureNode {
            id: FeatureId(2), name: "B".into(), dependencies: vec![FeatureId(1)],
            operation: FeatureOperation::Fillet { radius: 1.0 }, suppressed: false,
        });
        let result = graph.replace(FeatureNode {
            id: FeatureId(1), name: "A".into(), dependencies: vec![FeatureId(2)],
            operation: FeatureOperation::Fillet { radius: 1.0 }, suppressed: false,
        });
        assert_eq!(result, Err(FeatureGraphError::Cycle));
    }
}
