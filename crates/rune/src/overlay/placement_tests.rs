use super::*;

#[test]
fn edge_respects_negative_monitor_origin_and_side_taskbar() {
    let at = Placement {
        size: (201.0, 101.0),
        edge: ScreenEdge::Bottom,
        margin: -5.0,
        align: Align::End,
        inset: -9.0,
    };
    for scale in [1.0_f64, 1.25, 1.5, 2.0] {
        let bounds = [-1880, -300, 0, 720];
        let p = edge_position(at, scale, bounds);
        assert_eq!(p.x + (201.0 * scale).round() as i32, 0);
        assert_eq!(p.y + (101.0 * scale).round() as i32, 720);
        let p = edge_position(
            Placement {
                edge: ScreenEdge::Top,
                align: Align::Start,
                ..at
            },
            scale,
            bounds,
        );
        assert_eq!((p.x, p.y), (-1880, -300));
    }
}

#[test]
fn inverted_and_degenerate_work_areas_collapse_at_the_origin() {
    for align in [Align::Start, Align::Center, Align::End] {
        let at = Placement {
            size: (100.0, 50.0),
            edge: ScreenEdge::Bottom,
            margin: 5.0,
            align,
            inset: 10.0,
        };
        for bounds in [
            [10, -50, -1, -100],
            [10, -50, 10, -50],
            [10, -50, i32::MIN, i32::MIN],
        ] {
            assert_eq!(
                edge_position(at, 1.25, bounds),
                PhysicalPosition::new(10, -50)
            );
        }
    }
}
