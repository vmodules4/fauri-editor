//! 4x4 affine matrices for the hand converter (column major: `m[col][row]`).

pub type Mat = [[f64; 4]; 4];

pub fn to_mat(m: &ufbx::Matrix) -> Mat {
    [
        [m.m00, m.m10, m.m20, 0.0],
        [m.m01, m.m11, m.m21, 0.0],
        [m.m02, m.m12, m.m22, 0.0],
        [m.m03, m.m13, m.m23, 1.0],
    ]
}

/// The same frame with unit-length axes.
pub fn rigid(mut m: Mat) -> Mat {
    for column in m.iter_mut().take(3) {
        let length = (column[0] * column[0] + column[1] * column[1] + column[2] * column[2]).sqrt();
        for value in column.iter_mut().take(3) {
            *value /= length;
        }
    }
    m
}

/// Inverse of an affine matrix (rotation/scale + translation).
pub fn invert(m: &Mat) -> Mat {
    let a = [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]];
    // a[col][row]; build the 3x3 inverse via the adjugate.
    let e = |c: usize, r: usize| a[c][r];
    let det = e(0, 0) * (e(1, 1) * e(2, 2) - e(2, 1) * e(1, 2)) - e(1, 0) * (e(0, 1) * e(2, 2) - e(2, 1) * e(0, 2))
        + e(2, 0) * (e(0, 1) * e(1, 2) - e(1, 1) * e(0, 2));
    let mut inv = [[0.0; 3]; 3]; // inv[col][row]
    for row in 0..3 {
        for col in 0..3 {
            // inverse(row, col) = cofactor(col, row) / det
            let (c1, c2) = ((row + 1) % 3, (row + 2) % 3);
            let (r1, r2) = ((col + 1) % 3, (col + 2) % 3);
            inv[col][row] = (e(c1, r1) * e(c2, r2) - e(c2, r1) * e(c1, r2)) / det;
        }
    }
    let t = [m[3][0], m[3][1], m[3][2]];
    let mut out = [[0.0; 4]; 4];
    for col in 0..3 {
        for row in 0..3 {
            out[col][row] = inv[col][row];
        }
    }
    for row in 0..3 {
        out[3][row] = -(0..3).map(|k| inv[k][row] * t[k]).sum::<f64>();
    }
    out[3][3] = 1.0;
    out
}
