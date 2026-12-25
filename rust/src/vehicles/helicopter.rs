use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use crate::scenes::SceneId;

use super::{
    VehicleConfig, VehicleDrawing, VehicleId, VehicleMode, VehiclePhysics, circle_points,
};

/// Helicopter overrides only rotorcraft-specific physics & drawing properties.
/// Allowed in Cavern and Water stages; other scenes remain locked.
pub fn config() -> VehicleConfig {
    VehicleConfig {
        id: VehicleId::Helicopter,
        physics: VehiclePhysics {
            mode: VehicleMode::Rotorcraft,
            allowed_scenes: Some(&[SceneId::Cavern, SceneId::Water]),

            chassis_mass: 18.0,
            center_of_mass: Vector2::new(2.0, 4.0),
            // Rotor mast / canopy crash sensor detects ceiling hits and inverted floor impacts.
            head_sensor_offset: Vector2::new(2.0, -34.0),
            head_sensor_radius: 13.0,
            spawn_clearance_y: 40.0,

            driver_anchor: Vector2::new(16.0, 0.0),
            driver_head_offset: Vector2::new(0.0, -11.5),
            driver_head_radius: 6.8,
            driver_torso_radius: 5.2,
            driver_torso_height: 15.0,

            rotor_lift_force: 29_500.0,
            rotor_forward_force: 11_800.0,
            rotor_brake_force: 9_200.0,
            rotor_max_pitch: 0.28,
            rotor_stabilize_gain: 280_000.0,
            rotor_linear_damp: 0.88,

            fuel_capacity: 100.0,
            fuel_drain_idle: 1.8,
            fuel_drain_throttle: 3.6,

            build_chassis_collider,
            ..VehiclePhysics::default()
        },
        drawing: VehicleDrawing {
            main_rotor_anchor: Vector2::new(2.0, -34.0),
            main_rotor_span: 76.0,
            tail_rotor_anchor: Vector2::new(-78.0, -13.0),
            tail_rotor_radius: 13.0,
            preview_scale: 0.78,
            preview_offset: Vector2::new(8.0, 0.0),
            build_chassis_visuals,
            build_driver_torso_visuals,
            build_driver_head_visuals,
            ..VehicleDrawing::default()
        },
    }
}

fn build_chassis_collider() -> PackedVector2Array {
    // Fuselage + bottom landing skids envelope so the helicopter lands smoothly on flat ridges.
    PackedVector2Array::from(&[
        Vector2::new(-76.0, -12.0),
        Vector2::new(-18.0, -24.0),
        Vector2::new(28.0, -22.0),
        Vector2::new(50.0, 2.0),
        Vector2::new(42.0, 32.0),
        Vector2::new(-32.0, 32.0),
        Vector2::new(-44.0, 14.0),
    ])
}

/// Pure-black side-view helicopter silhouette with open cockpit frame, tapered tail boom,
/// vertical stabilizer, rotor mast, and twin landing skids.
fn build_chassis_visuals(parent: &mut Node2D, color: Color) {
    // Rear engine cowling & lower cabin hull (leaves open cockpit window for the pilot!).
    let mut hull = Polygon2D::new_alloc();
    hull.set_color(color);
    hull.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-24.0, 14.0),
        Vector2::new(-24.0, -18.0),
        Vector2::new(-6.0, -24.0),
        Vector2::new(22.0, -22.0),
        Vector2::new(16.0, -14.0),
        Vector2::new(0.0, -14.0),
        Vector2::new(0.0, 6.0),
        Vector2::new(34.0, 6.0),
        Vector2::new(44.0, -2.0),
        Vector2::new(52.0, 8.0),
        Vector2::new(42.0, 18.0),
        Vector2::new(-16.0, 18.0),
    ]));
    parent.add_child(&hull);

    // Curved front windshield frame enclosing the open cockpit bubble.
    let mut canopy_frame = Line2D::new_alloc();
    canopy_frame.set_default_color(color);
    canopy_frame.set_width(4.5);
    canopy_frame.set_points(&PackedVector2Array::from(&[
        Vector2::new(18.0, -20.0),
        Vector2::new(36.0, -13.0),
        Vector2::new(48.0, 4.0),
    ]));
    parent.add_child(&canopy_frame);

    // Cyclic control stick inside cockpit meeting the pilot's hand.
    let mut stick = Line2D::new_alloc();
    stick.set_default_color(color);
    stick.set_width(3.0);
    stick.set_points(&PackedVector2Array::from(&[
        Vector2::new(30.0, 7.0),
        Vector2::new(28.0, -4.5),
    ]));
    parent.add_child(&stick);

    // Tapered tail boom extending left from the fuselage.
    let mut tail_boom = Polygon2D::new_alloc();
    tail_boom.set_color(color);
    tail_boom.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-22.0, -12.0),
        Vector2::new(-78.0, -15.0),
        Vector2::new(-78.0, -9.0),
        Vector2::new(-22.0, 0.0),
    ]));
    parent.add_child(&tail_boom);

    // Vertical tail fin at the back tip.
    let mut tail_fin = Polygon2D::new_alloc();
    tail_fin.set_color(color);
    tail_fin.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-72.0, -13.0),
        Vector2::new(-84.0, -28.0),
        Vector2::new(-74.0, -28.0),
        Vector2::new(-64.0, -12.0),
    ]));
    parent.add_child(&tail_fin);

    // Top rotor mast & hub cap.
    let mut mast = Line2D::new_alloc();
    mast.set_default_color(color);
    mast.set_width(5.5);
    mast.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.0, -22.0),
        Vector2::new(2.0, -34.0),
    ]));
    parent.add_child(&mast);

    let mut mast_cap = Polygon2D::new_alloc();
    mast_cap.set_color(color);
    mast_cap.set_polygon(&circle_points(Vector2::new(2.0, -34.0), 4.5, 10));
    parent.add_child(&mast_cap);

    // Landing skids + twin angled support struts.
    let mut skid = Line2D::new_alloc();
    skid.set_default_color(color);
    skid.set_width(4.5);
    skid.set_points(&PackedVector2Array::from(&[
        Vector2::new(-32.0, 30.0),
        Vector2::new(38.0, 30.0),
        Vector2::new(47.0, 24.0),
    ]));
    parent.add_child(&skid);

    for (top, bot) in [
        (Vector2::new(-12.0, 16.0), Vector2::new(-18.0, 30.0)),
        (Vector2::new(24.0, 16.0), Vector2::new(28.0, 30.0)),
    ] {
        let mut leg = Line2D::new_alloc();
        leg.set_default_color(color);
        leg.set_width(4.0);
        leg.set_points(&PackedVector2Array::from(&[top, bot]));
        parent.add_child(&leg);
    }
}

/// Full seated pilot silhouette (torso, arm gripping cyclic stick, and bent legs + boots
/// tucked inside the lower cockpit cabin while seated, fully visible when detached).
/// Origin is `driver_anchor = (16.0, 0.0)`.
fn build_driver_torso_visuals(parent: &mut Node2D, color: Color) {
    let mut torso = Polygon2D::new_alloc();
    torso.set_color(color);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-5.5, 7.0),
        Vector2::new(-4.5, -6.5),
        Vector2::new(3.5, -6.5),
        Vector2::new(5.5, 7.0),
    ]));
    parent.add_child(&torso);

    // Seated pilot legs tucked inside the lower cockpit hull, fully visible when ejected.
    let mut leg_back = Line2D::new_alloc();
    leg_back.set_default_color(color);
    leg_back.set_width(4.8);
    leg_back.set_points(&PackedVector2Array::from(&[
        Vector2::new(-1.0, 6.0),
        Vector2::new(9.5, 8.0),
        Vector2::new(12.5, 16.0),
        Vector2::new(17.0, 16.0),
    ]));
    parent.add_child(&leg_back);

    let mut leg_front = Line2D::new_alloc();
    leg_front.set_default_color(color);
    leg_front.set_width(5.0);
    leg_front.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.0, 6.0),
        Vector2::new(12.0, 7.5),
        Vector2::new(15.5, 15.5),
        Vector2::new(20.0, 15.5),
    ]));
    parent.add_child(&leg_front);

    let mut arm = Line2D::new_alloc();
    arm.set_default_color(color);
    arm.set_width(3.5);
    arm.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.0, -4.0),
        Vector2::new(8.5, -2.5),
        Vector2::new(12.5, -4.5),
    ]));
    parent.add_child(&arm);
}

/// Pilot flight helmet centered at `driver_anchor + driver_head_offset`.
fn build_driver_head_visuals(parent: &mut Node2D, color: Color) {
    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(color);
    helmet.set_polygon(&circle_points(Vector2::ZERO, 6.8, 16));
    parent.add_child(&helmet);
}
