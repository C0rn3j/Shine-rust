use shinemap::{
    brush::{Brush, Plane},
    map::{Face, parse_map},
};

fn cube() -> Vec<Face<'static>> {
    parse_map(include_bytes!("fixtures/brush.map"))
        .unwrap()
        .remove(0)
        .brushes
        .remove(0)
}

#[test]
fn cube_has_six_outward_faces() {
    let mut faces = cube();
    faces.reverse();
    let brush = Brush::build(&faces).unwrap();
    assert_eq!(brush.mins, [0.; 3]);
    assert_eq!(brush.maxs, [64.; 3]);
    assert_eq!(brush.volume(), 64. * 64. * 64.);
    assert_eq!(brush.sides.len(), 6);
    for (i, s) in brush.sides.iter().enumerate() {
        assert_eq!(s.source, Some(5 - i));
        assert_eq!(s.winding.len(), 4);
        assert_eq!(s.area(), 4096.);
        assert_eq!(s.plane.normal[i / 2], if i % 2 == 0 { -1. } else { 1. });
    }
}

#[test]
fn sloping_tetrahedron_adds_three_bevels() {
    let mut faces = cube();
    faces[5].points = [[64., 0., 0.], [0., 0., 64.], [0., 64., 0.]];
    faces.remove(3);
    faces.remove(1);
    let brush = Brush::build(&faces).unwrap();
    assert_eq!(brush.sides.len(), 7);
    for i in [1, 3, 5] {
        assert!(brush.sides[i].source.is_none());
        assert_eq!(brush.sides[i].plane.distance, 64.);
        assert!(brush.sides[i].winding.is_empty());
    }
    assert_eq!(brush.sides[6].winding.len(), 3);
    assert!((brush.volume() - 64f64.powi(3) / 6.).abs() < 1e-6);
}

#[test]
fn plane_snapping_uses_strict_thresholds() {
    let x = |v| {
        Plane::from_points([[v, 0., 0.], [v, 0., 1.], [v, 1., 0.]])
            .unwrap()
            .distance
    };
    assert_eq!(x(-4.009), -4.);
    assert_ne!(x(-4.011), -4.);
    let normal = |v| {
        Plane::from_points([[0., 0., 0.], [0., 0., 1.], [v, 1., 0.]])
            .unwrap()
            .normal
    };
    assert_eq!(normal(0.004), [1., 0., 0.]);
    assert_ne!(normal(0.005), [1., 0., 0.]);
}

#[test]
fn invalid_brush_diagnostics() {
    let mut faces = cube();
    faces.pop();
    assert!(Brush::build(&faces).unwrap_err().contains("unbounded"));
    faces[1].points = faces[0].points;
    assert!(Brush::build(&faces).unwrap_err().contains("duplicate"));
    faces[1].points.swap(0, 1);
    assert!(Brush::build(&faces).unwrap_err().contains("mirrored"));
    faces[0].points = [[0.; 3]; 3];
    assert!(Brush::build(&faces).unwrap_err().contains("degenerate"));
}
