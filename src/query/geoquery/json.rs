//! The JSON form of a geoquery: the `GeoQuery` object of NGSI-LD clause 5.2.13, which the `Query` data type (clause
//! 5.2.23) and a subscription carry as their `geoQ` member.

use crate::{
    model::{
        DocumentError,
        MemberError,
        RawJson,
        geometry::Shape,
        reader::{core_parsed, core_string, core_text, object, once, parse_json, required, unexpected, within},
    },
    query::{
        ParseError,
        geoquery::{GeoQuery, GeoRelation},
    },
};
use jstrict::{Object, Value as Json, object::Entry};

/// A member of the `GeoQuery` object.
///
/// NGSI-LD Table 5.2.13-1.
///
/// The enum is `#[non_exhaustive]`: later versions of the specification may add members to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::Display, strum::EnumString, strum::IntoStaticStr)]
#[non_exhaustive]
pub enum GeoQueryMember {
    /// `georel`.
    #[strum(serialize = "georel")]
    Georel,
    /// `geometry`.
    #[strum(serialize = "geometry")]
    Geometry,
    /// `coordinates`.
    #[strum(serialize = "coordinates")]
    Coordinates,
    /// `geoproperty`.
    #[strum(serialize = "geoproperty")]
    Geoproperty,
}

/// Why JSON data is not a `GeoQuery` object.
///
/// NGSI-LD clause 5.2.13 defines the object. A reader reports the error as a
/// [`DocumentError<GeoQueryError>`](DocumentError), whose `path` names the member at fault.
// `ParseError` carries no `Clone` or equality, so neither can the error that chains it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GeoQueryError {
    /// A problem every reader can meet: the text is not JSON, the data is not an object, a member is missing,
    /// repeated, unknown or not a string, `geoproperty` is not an attribute name, or `geometry` and `coordinates`
    /// do not make a geometry NGSI-LD accepts (clause 4.7.1).
    #[error(transparent)]
    Member(#[from] MemberError),
    /// `georel` is not a geo-relationship of clause 4.10.
    #[error("invalid geo-relationship")]
    Relation {
        /// Why the relationship is invalid.
        #[source]
        source: ParseError,
    },
    /// `coordinates` is a string, alone or as the one item of an array, that does not hold JSON (clause 4.7.2).
    #[error("coordinates written as a string must hold JSON")]
    CoordinatesNotJson,
}

/// Reads `georel`, whose Core term has no type mapping.
fn read_relation(json: Json) -> Result<GeoRelation, DocumentError<GeoQueryError>> {
    core_string(json, GeoQueryMember::Georel.into())?
        .parse()
        .map_err(|source| DocumentError::top(GeoQueryError::Relation { source }))
}

/// Reads `coordinates`: a JSON array or, for JSON-LD compatibility, a string holding one (clause 4.7.2).
///
/// The Core term `coordinates` has a `@list` container, so JSON-LD compaction writes the string as the one item of an
/// array (JSON-LD 1.1 API section 6.1.2, step 12.8.7.1), and as a value object under a user context that sets a
/// default language or base direction (see [`core_text`]). A one-item array holding a string is never `GeoJSON`
/// coordinates, so it is read as the string.
fn read_coordinates(json: Json) -> Result<Json, DocumentError<GeoQueryError>> {
    match json {
        Json::String(encoded) => encoded_coordinates(encoded.as_str()),
        Json::Array(items) => {
            if let [item] = items.as_slice()
                && let Some(encoded) = core_text(item)
            {
                return encoded_coordinates(encoded).map_err(|error| error.at_index(0));
            }
            Ok(Json::Array(items))
        }
        coordinates @ (Json::Null | Json::Boolean(_) | Json::Number(_) | Json::Object(_)) => Ok(coordinates),
    }
}

/// Reads coordinates written as a string (clause 4.7.2).
fn encoded_coordinates(encoded: &str) -> Result<Json, DocumentError<GeoQueryError>> {
    encoded.parse().map_err(|_| DocumentError::top(GeoQueryError::CoordinatesNotJson))
}

impl GeoQuery {
    /// Reads the text of a `GeoQuery` object (NGSI-LD clause 5.2.13), the JSON form of the `geoQ` member of a
    /// subscription or a query. `coordinates` is a JSON array or, for JSON-LD compatibility, a string holding one
    /// (clauses 5.2.13 and 4.7.2), which JSON-LD compaction writes as the one item of an array.
    ///
    /// ```
    /// use ngsi_ld::query::geoquery::GeoQuery;
    ///
    /// let query =
    ///     GeoQuery::parse(r#"{"georel": "within", "geometry": "Point", "coordinates": "[8,40]"}"#)?;
    /// assert_eq!(
    ///     query.render().to_string(),
    ///     r#"{"georel":"within","geometry":"Point","coordinates":[8,40]}"#
    /// );
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError<GeoQueryError>`](DocumentError) naming the member at fault and what is missing or
    /// invalid.
    pub fn parse(text: &str) -> Result<Self, DocumentError<GeoQueryError>> {
        Self::from_json(parse_json(text)?)
    }

    /// Writes the `GeoQuery` object in canonical form: `georel`, `geometry`, `coordinates` as a JSON array, and
    /// `geoproperty` when one is named, in the order Annex C.4 writes them.
    #[must_use]
    pub fn render(&self) -> RawJson {
        RawJson::from_json(self.to_json())
    }

    /// Reads a `GeoQuery` object (Table 5.2.13-1). `coordinates` is a JSON array or, for JSON-LD compatibility, a
    /// string holding one (clauses 5.2.13 and 4.7.2), alone or as the one item of an array.
    pub(crate) fn from_json(json: Json) -> Result<Self, DocumentError<GeoQueryError>> {
        let mut relation = None;
        let mut geometry_type = None;
        let mut coordinates = None;
        let mut geoproperty = None;
        for Entry { key, value } in object(json)? {
            let key = key.as_str();
            let Ok(member) = key.parse::<GeoQueryMember>() else {
                return Err(unexpected(key));
            };
            let key = member.into();
            match member {
                GeoQueryMember::Georel => once(&mut relation, key, within(key, read_relation(value))?)?,
                // `georel`, `geometry` and `geoproperty` are strings under Core terms with no type mapping.
                // `coordinates` has a list container, under which JSON-LD compaction writes an array of numbers or
                // of arrays as the array it is, and a string as an array of that string.
                GeoQueryMember::Geometry => once(&mut geometry_type, key, within(key, core_string(value, key))?)?,
                GeoQueryMember::Coordinates => once(&mut coordinates, key, within(key, read_coordinates(value))?)?,
                GeoQueryMember::Geoproperty => once(&mut geoproperty, key, within(key, core_parsed(value, key))?)?,
            }
        }
        let relation = required(relation, GeoQueryMember::Georel.into())?;
        let geometry_type = required(geometry_type, GeoQueryMember::Geometry.into())?;
        let coordinates = required(coordinates, GeoQueryMember::Coordinates.into())?;
        let geometry = Shape::from_parts(&geometry_type, &coordinates).map_err(|source| DocumentError::top(MemberError::Geometry { source }.into()))?;
        Ok(Self {
            relation,
            geometry,
            geoproperty,
        })
    }

    /// Writes the `GeoQuery` object: `georel`, `geometry`, `coordinates` as a JSON array, and `geoproperty` when
    /// one is named, in the order Annex C.4 writes them.
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.push(<&str>::from(GeoQueryMember::Georel).into(), Json::from(self.relation.to_string()));
        object.push(<&str>::from(GeoQueryMember::Geometry).into(), Json::from(self.geometry.type_name()));
        object.push(<&str>::from(GeoQueryMember::Coordinates).into(), self.geometry.coordinates_json());
        if let Some(geoproperty) = &self.geoproperty {
            object.push(<&str>::from(GeoQueryMember::Geoproperty).into(), Json::from(geoproperty.as_ref()));
        }
        Json::Object(object)
    }
}
