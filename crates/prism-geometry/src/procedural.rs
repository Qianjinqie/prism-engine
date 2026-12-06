//! V3.6 · 程序化多面网格（D2：用户未提供模型时的诚实占位）。
//!
//! `icosphere` 是标准二十面体 + 匀速细分：12 顶点 / 20 面起步，每次细分
//! 每条边取中点并归一化到球面，面数 ×4。它有三个出片必需的性质：
//! 1. 真实多面体：多个朝向不同的面 → 法线明暗可辨；
//! 2. 有前后遮挡：球面背面的面被前面的面挡住 → 深度通道有画面证据；
//! 3. 有清晰棱线：相机 Dolly / Truck 时轮廓与棱线位置连续变化。
//!
//! 确定性：初值与细分只用 + − × ÷ 与 IEEE 精确 `sqrt`；中点缓存用
//! `BTreeMap`（禁 HashMap）；同参数两跑逐位一致。零第三方依赖。

use std::collections::BTreeMap;

use prism_math::Vec3;

/// 程序化二十面体细分球。
///
/// `subdivisions` 钳到 `[0,4]`（4 次 = 5120 面，足够出片；更多无意义）。
/// 返回 `(顶点, 三角形索引流)`，可直接装进 `prism_gpu::scene_req::MeshReq`。
pub fn icosphere(subdivisions: u32) -> (Vec<Vec3>, Vec<u32>) {
    let phi = (1.0_f32 + 5.0_f32.sqrt()) * 0.5;
    let mut verts = vec![
        Vec3::new(-1.0, phi, 0.0), Vec3::new(1.0, phi, 0.0),
        Vec3::new(-1.0, -phi, 0.0), Vec3::new(1.0, -phi, 0.0),
        Vec3::new(0.0, -1.0, phi), Vec3::new(0.0, 1.0, phi),
        Vec3::new(0.0, -1.0, -phi), Vec3::new(0.0, 1.0, -phi),
        Vec3::new(phi, 0.0, -1.0), Vec3::new(phi, 0.0, 1.0),
        Vec3::new(-phi, 0.0, -1.0), Vec3::new(-phi, 0.0, 1.0),
    ];
    for v in verts.iter_mut() {
        let len = v.length();
        if len > 0.0 {
            *v = *v / len;
        }
    }
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    fn midpoint(
        verts: &mut Vec<Vec3>,
        cache: &mut BTreeMap<(u32, u32), u32>,
        a: u32,
        b: u32,
    ) -> u32 {
        let key = if a <= b { (a, b) } else { (b, a) };
        if let Some(&idx) = cache.get(&key) {
            return idx;
        }
        let p = (verts[a as usize] + verts[b as usize]) * 0.5;
        let len = p.length();
        let q = if len > 0.0 { p / len } else { p };
        let idx = verts.len() as u32;
        verts.push(q);
        cache.insert(key, idx);
        idx
    }

    for _ in 0..subdivisions.min(4) {
        let mut cache: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let mut next: Vec<[u32; 3]> = Vec::with_capacity(faces.len() * 4);
        for f in &faces {
            let ab = midpoint(&mut verts, &mut cache, f[0], f[1]);
            let bc = midpoint(&mut verts, &mut cache, f[1], f[2]);
            let ca = midpoint(&mut verts, &mut cache, f[2], f[0]);
            next.push([f[0], ab, ca]);
            next.push([f[1], bc, ab]);
            next.push([f[2], ca, bc]);
            next.push([ab, bc, ca]);
        }
        faces = next;
    }

    let mut indices = Vec::with_capacity(faces.len() * 3);
    for f in faces {
        indices.extend_from_slice(&f);
    }
    (verts, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subdivision_counts_and_determinism() {
        let (v0, i0) = icosphere(0);
        assert_eq!((v0.len(), i0.len()), (12, 60));
        let (v1, i1) = icosphere(1);
        assert_eq!((v1.len(), i1.len()), (42, 240));
        assert_eq!((v1, i1), icosphere(1));
    }

    #[test]
    fn all_vertices_lie_on_unit_sphere() {
        let (v, _) = icosphere(2);
        for p in v {
            assert!((p.length() - 1.0).abs() < 1e-5);
        }
    }
}
