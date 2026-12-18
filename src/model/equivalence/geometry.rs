//! The equivalence of geometries, whose coordinates are numbers.

use crate::model::{
    Equivalent,
    geometry::{BoundingBox, ForeignMembers, Geometry, LineString, LinearRing, Polygon, Position, Shape},
};

/// Two geometries are equivalent when their shapes, bounding boxes and foreign members are.
impl Equivalent for Geometry {
    fn equivalent(&self, other: &Self) -> bool {
        self.shape().equivalent(other.shape()) && self.bbox().equivalent(&other.bbox()) && self.foreign_members().equivalent(other.foreign_members())
    }
}

/// Two shapes are equivalent when they are of the same type and their positions are equivalent in order.
impl Equivalent for Shape {
    fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Point(position), Self::Point(other)) => position.equivalent(other),
            (Self::MultiPoint(positions), Self::MultiPoint(others)) => positions.equivalent(others),
            (Self::LineString(line), Self::LineString(other)) => line.equivalent(other),
            (Self::MultiLineString(lines), Self::MultiLineString(others)) => lines.equivalent(others),
            (Self::Polygon(polygon), Self::Polygon(other)) => polygon.equivalent(other),
            (Self::MultiPolygon(polygons), Self::MultiPolygon(others)) => polygons.equivalent(others),
            (
                Self::Point(_) | Self::MultiPoint(_) | Self::LineString(_) | Self::MultiLineString(_) | Self::Polygon(_) | Self::MultiPolygon(_),
                Self::Point(_) | Self::MultiPoint(_) | Self::LineString(_) | Self::MultiLineString(_) | Self::Polygon(_) | Self::MultiPolygon(_),
            ) => false,
        }
    }
}

/// Two positions are equivalent when their coordinates are equivalent numbers.
impl Equivalent for Position {
    fn equivalent(&self, other: &Self) -> bool {
        self.longitude().equivalent(other.longitude()) && self.latitude().equivalent(other.latitude()) && self.altitude().equivalent(&other.altitude())
    }
}

/// Two line strings are equivalent when their positions are, in order.
impl Equivalent for LineString {
    fn equivalent(&self, other: &Self) -> bool {
        self.positions().equivalent(other.positions())
    }
}

/// Two linear rings are equivalent when their positions are, in order.
impl Equivalent for LinearRing {
    fn equivalent(&self, other: &Self) -> bool {
        self.positions().equivalent(other.positions())
    }
}

/// Two polygons are equivalent when their rings are, in order.
impl Equivalent for Polygon {
    fn equivalent(&self, other: &Self) -> bool {
        self.rings().equivalent(other.rings())
    }
}

/// Two bounding boxes are equivalent when their corners are.
impl Equivalent for BoundingBox {
    fn equivalent(&self, other: &Self) -> bool {
        self.south_west().equivalent(other.south_west()) && self.north_east().equivalent(other.north_east())
    }
}

/// Two sets of foreign members are equivalent when they hold the same names with equivalent values, whatever their
/// order.
impl Equivalent for ForeignMembers {
    fn equivalent(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(name, value)| other.get(name).is_some_and(|other| value.equivalent(other)))
    }
}
