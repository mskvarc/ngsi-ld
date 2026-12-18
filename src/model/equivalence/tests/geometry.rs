//! Geometries: shapes, positions in order with equivalent coordinates, bounding boxes and foreign members (IETF RFC
//! 7946).

use crate::model::{
    Equivalent,
    Number,
    geometry::{BoundingBox, Geometry, LineString, LinearRing, Polygon, Position, Shape},
};

fn position(longitude: &str, latitude: &str) -> Position {
    let coordinate = |text: &str| -> Number { text.parse().unwrap() };
    Position::try_from_numbers(coordinate(longitude), coordinate(latitude)).unwrap()
}

/// The square from (0, 0) to (1, 1), its coordinates written with `zero` and `one`.
fn square(zero: &str, one: &str) -> Shape {
    let ring = LinearRing::try_new(vec![
        position(zero, zero),
        position(one, zero),
        position(one, one),
        position(zero, one),
        position(zero, zero),
    ])
    .unwrap();
    Shape::Polygon(Polygon::try_new(vec![ring]).unwrap())
}

#[test]
fn positions_with_equivalent_coordinates_are_equivalent() {
    assert!(position("13.3986", "52.5547").equivalent(&position("13.39860", "52.5547e0")));
    assert!(!position("13.3986", "52.5547").equivalent(&position("52.5547", "13.3986")));
    let high = Position::try_from_numbers_with_altitude("1".parse().unwrap(), "2".parse().unwrap(), "100".parse().unwrap()).unwrap();
    assert!(high.equivalent(&Position::try_from_numbers_with_altitude("1.0".parse().unwrap(), "2".parse().unwrap(), "1e2".parse().unwrap()).unwrap()));
    assert!(!high.equivalent(&position("1", "2")));
}

#[test]
fn shapes_compare_by_type_and_positions_in_order() {
    assert!(square("0", "1").equivalent(&square("0.0", "1.00")));
    assert!(!square("0", "1").equivalent(&square("0", "2")));
    let line = |positions: Vec<Position>| Shape::LineString(LineString::try_new(positions).unwrap());
    let forth = line(vec![position("0", "0"), position("1", "1")]);
    assert!(forth.equivalent(&line(vec![position("0.0", "0"), position("1", "1.0")])));
    assert!(!forth.equivalent(&line(vec![position("1", "1"), position("0", "0")])));
    assert!(!Shape::Point(position("0", "0")).equivalent(&Shape::MultiPoint(vec![position("0", "0")])));
    assert!(Shape::MultiPoint(vec![position("0", "0")]).equivalent(&Shape::MultiPoint(vec![position("0e0", "0")])));
}

#[test]
fn geometries_compare_bounding_boxes_and_foreign_members() {
    let boxed = |one: &str| {
        Geometry::from(square("0", "1"))
            .with_bbox(BoundingBox::try_new(position("0", "0"), position(one, one)).unwrap())
            .unwrap()
    };
    assert!(boxed("1").equivalent(&boxed("1.0")));
    assert!(!boxed("1").equivalent(&Geometry::from(square("0", "1"))));
    let named = |members: [(&str, &str); 2]| {
        members
            .into_iter()
            .fold(Geometry::from(Shape::Point(position("0", "0"))), |geometry, (name, value)| {
                geometry.with_foreign_member(name.parse().unwrap(), value.parse().unwrap())
            })
    };
    assert!(
        named([("plot", r#"{"area": 4.0, "unit": "m2"}"#), ("label", r#""7""#)])
            .equivalent(&named([("label", r#""7""#), ("plot", r#"{"unit": "m2", "area": 4}"#)]))
    );
    assert!(!named([("plot", "4"), ("label", r#""7""#)]).equivalent(&named([("plot", "4"), ("label", r#""8""#)])));
}
