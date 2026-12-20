//! The Fresnel and Layer Weight nodes: how a surface looks at its rim, by the angle it is seen
//! at - Blender's own formulas, with the surface's own normal and both of its sides alike.

use super::emit::{Gen, Res};
use super::graph::Node;

impl<'a> Gen<'a> {
    /// How squarely the surface faces the camera: 1 head on, 0 at its rim (both sides alike).
    pub(super) fn facing(&mut self, name: &str, node: &'a Node) -> Res<String> {
        self.here(name, "the direction the surface is seen from")?;
        if node.inputs.get("Normal").is_some_and(|input| input.from.is_some()) {
            return Err(self.bad(name, "has its Normal plugged in: it reads the surface's own normal here"));
        }
        self.needs.to_camera = true;
        Ok(self.bind("abs(dot(normalize(in.to_camera), normalize(in.normal)))".to_owned()))
    }

    /// Blender's Fresnel of a surface of index of refraction `ior`, seen from outside: little
    /// head on, 1 at the rim.
    pub(super) fn fresnel(&mut self, name: &str, node: &'a Node, ior: &str) -> Res<String> {
        let c = self.facing(name, node)?;
        let g2 = self.bind(format!("{ior} * {ior} - 1.0 + {c} * {c}"));
        let g = self.bind(format!("sqrt(max({g2}, 0.0))"));
        let a = self.bind(format!("({g} - {c}) / ({g} + {c})"));
        let b = self.bind(format!("({c} * ({g} + {c}) - 1.0) / ({c} * ({g} - {c}) + 1.0)"));
        Ok(self.bind(format!("select(1.0, 0.5 * {a} * {a} * (1.0 + {b} * {b}), {g2} > 0.0)")))
    }
}
