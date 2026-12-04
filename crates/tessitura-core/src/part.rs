//! The `Part` contract: the in-memory mesh the geometry core builds —
//! vertex/face arrays in plain data, per-vertex zones, bone weights,
//! and UVs assigned per part before any join and snapshot-hashed
//! (DESIGN.md §2, stage 2). Mirrors the reference builder's `Part`
//! interface (`add_vert`, `add_face`, `merge`, `signed_volume`,
//! `flip_all`) as observed through the oracle dumps.

use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub indices: Vec<u32>,
    pub material: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub name: String,
    pub verts: Vec<[f64; 3]>,
    pub faces: Vec<Face>,
    pub zones: Vec<String>,
    /// Per-vertex bone weights as (bone, weight) pairs, in the order
    /// the weight functions produced them.
    pub weights: Vec<Vec<(String, f64)>>,
    pub uvs: Vec<[f64; 2]>,
}

impl Part {
    pub fn new(name: &str) -> Part {
        Part {
            name: name.to_string(),
            verts: Vec::new(),
            faces: Vec::new(),
            zones: Vec::new(),
            weights: Vec::new(),
            uvs: Vec::new(),
        }
    }

    /// Append a vertex with its zone, weights, and UV; returns its index.
    pub fn add_vert(
        &mut self,
        pos: [f64; 3],
        zone: &str,
        weights: Vec<(String, f64)>,
        uv: [f64; 2],
    ) -> u32 {
        self.verts.push(pos);
        self.zones.push(zone.to_string());
        self.weights.push(weights);
        self.uvs.push(uv);
        (self.verts.len() - 1) as u32
    }

    pub fn add_face(&mut self, indices: Vec<u32>, material: &str) {
        self.faces.push(Face {
            indices,
            material: material.to_string(),
        });
    }

    /// Append another part's geometry, offsetting face indices. The
    /// receiving part keeps its name (the body assembly merges every
    /// part into the torso part, which stays `torso`).
    pub fn merge(&mut self, other: Part) {
        let offset = self.verts.len() as u32;
        self.verts.extend(other.verts);
        self.zones.extend(other.zones);
        self.weights.extend(other.weights);
        self.uvs.extend(other.uvs);
        for face in other.faces {
            self.faces.push(Face {
                indices: face.indices.iter().map(|i| i + offset).collect(),
                material: face.material,
            });
        }
    }

    /// Signed volume under the mesh's current winding (fan
    /// triangulation per face). The builders use its sign to decide
    /// `flip_all`.
    pub fn signed_volume(&self) -> f64 {
        let mut volume = 0.0;
        for face in &self.faces {
            let idx = &face.indices;
            if idx.len() < 3 {
                continue;
            }
            let a = self.verts[idx[0] as usize];
            for w in 1..idx.len() - 1 {
                let b = self.verts[idx[w] as usize];
                let c = self.verts[idx[w + 1] as usize];
                volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
            }
        }
        volume / 6.0
    }

    /// Reverse every face's winding.
    pub fn flip_all(&mut self) {
        for face in &mut self.faces {
            face.indices.reverse();
        }
    }

    /// The builder's own UV snapshot hash, reproduced exactly:
    /// sha256 over `"{u:.6f},{v:.6f};"` for each UV pair in order
    /// (an empty part hashes to the sha256 of the empty string).
    /// Measured against the oracle dumps (torso `2d182d9d…`).
    pub fn uv_hash(&self) -> String {
        let mut text = String::new();
        for [u, v] in &self.uvs {
            text.push_str(&format!("{u:.6},{v:.6};"));
        }
        let digest = Sha256::digest(text.as_bytes());
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// O4 geometry digest (this programme's measurement definition):
    /// sha256 over the verts' f64 little-endian bytes, in order.
    pub fn verts_digest(&self) -> String {
        let mut h = Sha256::new();
        for v in &self.verts {
            for c in v {
                h.update(c.to_le_bytes());
            }
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// O4 face digest: per face, index bytes (u32 LE) then the
    /// material name's bytes, NUL-terminated per face.
    pub fn faces_digest(&self) -> String {
        let mut h = Sha256::new();
        for face in &self.faces {
            for i in &face.indices {
                h.update(i.to_le_bytes());
            }
            h.update(face.material.as_bytes());
            h.update([0u8]);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// O4 weights digest: per vertex, per (bone, weight) pair in
    /// order — bone bytes, NUL, weight f64 LE — with a 0x01 record
    /// terminator per vertex.
    pub fn weights_digest(&self) -> String {
        let mut h = Sha256::new();
        for vw in &self.weights {
            for (bone, w) in vw {
                h.update(bone.as_bytes());
                h.update([0u8]);
                h.update(w.to_le_bytes());
            }
            h.update([1u8]);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// O4 zones digest: zone strings in order, NUL-separated.
    pub fn zones_digest(&self) -> String {
        let mut h = Sha256::new();
        for z in &self.zones {
            h.update(z.as_bytes());
            h.update([0u8]);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_part() -> Part {
        let mut p = Part::new("tiny");
        p.add_vert(
            [0.0, 0.0, 0.0],
            "SKIN",
            vec![("mixamorig:Hips".into(), 1.0)],
            [0.0, 0.0],
        );
        p.add_vert(
            [1.0, 0.0, 0.0],
            "SKIN",
            vec![("mixamorig:Hips".into(), 1.0)],
            [0.25, 0.0],
        );
        p.add_vert(
            [0.0, 1.0, 0.0],
            "SKIN",
            vec![("mixamorig:Hips".into(), 1.0)],
            [0.0, 0.25],
        );
        p.add_face(vec![0, 1, 2], "Skin");
        p
    }

    #[test]
    fn empty_part_uv_hash_is_sha256_of_empty() {
        let p = Part::new("x");
        assert_eq!(
            p.uv_hash(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn merge_offsets_indices_and_keeps_name() {
        let mut a = tiny_part();
        let b = tiny_part();
        a.merge(b);
        assert_eq!(a.name, "tiny");
        assert_eq!(a.verts.len(), 6);
        assert_eq!(a.faces[1].indices, vec![3, 4, 5]);
    }

    #[test]
    fn signed_volume_of_unit_tetra() {
        let mut p = Part::new("tet");
        p.add_vert([0.0, 0.0, 0.0], "Z", vec![], [0.0, 0.0]);
        p.add_vert([1.0, 0.0, 0.0], "Z", vec![], [0.0, 0.0]);
        p.add_vert([0.0, 1.0, 0.0], "Z", vec![], [0.0, 0.0]);
        p.add_vert([0.0, 0.0, 1.0], "Z", vec![], [0.0, 0.0]);
        // Outward-wound tetrahedron faces.
        p.add_face(vec![0, 2, 1], "M");
        p.add_face(vec![0, 1, 3], "M");
        p.add_face(vec![0, 3, 2], "M");
        p.add_face(vec![1, 2, 3], "M");
        let v = p.signed_volume();
        assert!((v.abs() - 1.0 / 6.0).abs() < 1e-12, "volume {v}");
    }

    #[test]
    fn flip_all_reverses_winding_and_volume_sign() {
        let mut p = tiny_part();
        let before = p.signed_volume();
        p.flip_all();
        assert_eq!(p.faces[0].indices, vec![2, 1, 0]);
        assert!((p.signed_volume() + before).abs() < 1e-15);
    }
}
