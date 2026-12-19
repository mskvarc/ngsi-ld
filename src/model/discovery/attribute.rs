//! The attribute documents of discovery: the attribute list (NGSI-LD clauses 4.5.13 and 5.2.27) and the three
//! shapes of the `Attribute` data type of clause 5.2.28: an element of `attributeDetails`, an element of the
//! detailed attribute list (clause 4.5.14) and the information about one attribute (clause 4.5.15).

use crate::model::{
    AttributeKind,
    AttributeName,
    Context,
    DocumentError,
    EntityTypeName,
    RawJson,
    Uri,
    discovery::{
        DiscoveryType,
        members::{AttributeMembers, AttributeShape, expect_type, head, names, names_json, uri},
    },
    keyword::CONTEXT,
    reader::{context, object, once, parse_json, required, unexpected, within},
    representation::write::write_context,
};
use jstrict::{Object, Value as Json, object::Entry};

/// The attributes a broker holds instances of.
///
/// It is the answer of Retrieve Available Attributes (NGSI-LD clauses 4.5.13 and 5.2.27).
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::model::discovery::AttributeList;
///
/// let text = concat!(
///     r#"{"id":"urn:ngsi-ld:AttributeList:1","#,
///     r#""type":"AttributeList","attributeList":["speed","#,
///     r#""brandName"]}"#
/// );
/// let list = AttributeList::parse(text)?;
/// assert_eq!(list.attribute_list.len(), 2);
/// assert_eq!(list.render().to_string(), text);
/// let built = AttributeList::builder()
///     .id(iri!("urn:ngsi-ld:AttributeList:1"))
///     .attribute_list(["speed".parse()?, "brandName".parse()?])
///     .build();
/// assert_eq!(built, list);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct AttributeList {
    /// `id`: a URI identifying the list.
    #[builder(into)]
    pub id: Uri,
    /// `attributeList`: the attribute names, short where the request's context defines them.
    #[builder(default, with = |items: impl IntoIterator<Item = AttributeName>| items.into_iter().collect())]
    pub attribute_list: Vec<AttributeName>,
    /// The document's `@context`, when it carries one.
    pub context: Option<Context>,
}

impl AttributeList {
    /// Reads the list.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError`] naming the member at fault.
    pub fn parse(text: &str) -> Result<Self, DocumentError> {
        Self::from_json(parse_json(text)?)
    }

    /// Writes the list in canonical member order: `id`, `type`, `attributeList`, `@context`.
    #[must_use]
    pub fn render(&self) -> RawJson {
        let mut object = head(&self.id, DiscoveryType::AttributeList);
        object.push("attributeList".into(), names_json(&self.attribute_list));
        write_context(&mut object, self.context.as_ref());
        RawJson::from_json(Json::Object(object))
    }

    /// Reads the list from JSON already parsed.
    pub(crate) fn from_json(json: Json) -> Result<Self, DocumentError> {
        let mut id = None;
        let mut typed = None;
        let mut attribute_list = None;
        let mut document_context = None;
        for Entry { key, value } in object(json)? {
            let key = key.as_str();
            match key {
                "id" => once(&mut id, key, within(key, uri(value))?)?,
                "type" => once(&mut typed, key, expect_type(value, DiscoveryType::AttributeList)?)?,
                "attributeList" => once(&mut attribute_list, key, within(key, names(value, "attributeList"))?)?,
                CONTEXT => once(&mut document_context, key, within(key, context(value))?)?,
                other => return Err(unexpected(other)),
            }
        }
        required(typed, "type")?;
        Ok(Self {
            id: required(id, "id")?,
            attribute_list: required(attribute_list, "attributeList")?,
            context: document_context,
        })
    }
}

/// One attribute of an entity type, with the kinds its instances have.
///
/// It is an element of the `attributeDetails` of [`EntityTypeInfo`](crate::model::discovery::EntityTypeInfo): the
/// `Attribute` data type of NGSI-LD clause 5.2.28 restricted by Table 5.2.26-1 to `id`, `type`, `attributeName` and
/// `attributeTypes`.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::model::{AttributeKind, discovery::EntityTypeAttribute};
///
/// let speed = EntityTypeAttribute::builder()
///     .id(iri!("https://example.org/speed"))
///     .attribute_name("speed".parse()?)
///     .attribute_types([AttributeKind::Property])
///     .build();
/// assert_eq!(speed.attribute_name.as_ref(), "speed");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct EntityTypeAttribute {
    /// `id`: the Fully Qualified Name of the attribute.
    #[builder(into)]
    pub id: Uri,
    /// `attributeName`: the name of the attribute, short where the request's context defines it.
    pub attribute_name: AttributeName,
    /// `attributeTypes`: the kinds of the attribute's instances; `None` when the member is absent.
    #[builder(with = |items: impl IntoIterator<Item = AttributeKind>| items.into_iter().collect())]
    pub attribute_types: Option<Vec<AttributeKind>>,
}

impl EntityTypeAttribute {
    /// Reads an element of `attributeDetails`.
    pub(crate) fn from_json(json: Json) -> Result<Self, DocumentError> {
        let members = AttributeMembers::read(json, AttributeShape::EntityTypeElement)?;
        Ok(Self {
            id: members.id,
            attribute_name: members.attribute_name,
            attribute_types: members.attribute_types,
        })
    }

    /// Writes the element in canonical member order: `id`, `type`, `attributeName`, `attributeTypes`.
    pub(crate) fn to_object(&self) -> Object {
        AttributeMembers::write(&self.id, &self.attribute_name, None, self.attribute_types.as_deref(), None, None)
    }
}

/// One attribute with the entity types whose instances have it.
///
/// It is an element of the answer of Retrieve Details of Available Attributes (NGSI-LD clause 4.5.14): the `Attribute`
/// data type of clause 5.2.28 restricted by clause 5.7.9.4 to `id`, `type`, `attributeName` and `typeNames`.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::model::discovery::AttributeDetails;
///
/// let text = concat!(
///     r#"{"id":"https://example.org/speed","type":"Attribute","#,
///     r#""attributeName":"speed","typeNames":["Vehicle"]}"#
/// );
/// let speed = AttributeDetails::parse(text)?;
/// assert_eq!(speed.type_names.as_ref().map(Vec::len), Some(1));
/// assert_eq!(speed.render().to_string(), text);
/// let built = AttributeDetails::builder()
///     .id(iri!("https://example.org/speed"))
///     .attribute_name("speed".parse()?)
///     .type_names(["Vehicle".parse()?])
///     .build();
/// assert_eq!(built, speed);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct AttributeDetails {
    /// `id`: the Fully Qualified Name of the attribute.
    #[builder(into)]
    pub id: Uri,
    /// `attributeName`: the name of the attribute, short where the request's context defines it.
    pub attribute_name: AttributeName,
    /// `typeNames`: the entity types whose instances have the attribute; `None` when the member is absent.
    #[builder(with = |items: impl IntoIterator<Item = EntityTypeName>| items.into_iter().collect())]
    pub type_names: Option<Vec<EntityTypeName>>,
    /// The document's `@context`, when it carries one.
    pub context: Option<Context>,
}

impl AttributeDetails {
    /// Reads the document.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError`] naming the member at fault.
    pub fn parse(text: &str) -> Result<Self, DocumentError> {
        Self::from_json(parse_json(text)?)
    }

    /// Writes the document in canonical member order: `id`, `type`, `attributeName`, `typeNames`, `@context`.
    #[must_use]
    pub fn render(&self) -> RawJson {
        RawJson::from_json(Json::Object(AttributeMembers::write(
            &self.id,
            &self.attribute_name,
            None,
            None,
            self.type_names.as_deref(),
            self.context.as_ref(),
        )))
    }

    /// Reads the document from JSON already parsed, such as an element of the detailed list.
    pub(crate) fn from_json(json: Json) -> Result<Self, DocumentError> {
        let members = AttributeMembers::read(json, AttributeShape::Details)?;
        Ok(Self {
            id: members.id,
            attribute_name: members.attribute_name,
            type_names: members.type_names,
            context: members.context,
        })
    }
}

/// What a broker holds of one attribute.
///
/// It is the answer of Retrieve Available Attribute Information (NGSI-LD clauses 4.5.15 and 5.2.28).
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::model::{AttributeKind, discovery::AttributeInfo};
///
/// let text = concat!(
///     r#"{"id":"https://example.org/speed","type":"Attribute","#,
///     r#""attributeName":"speed","attributeCount":3,"#,
///     r#""attributeTypes":["Property"],"typeNames":["Vehicle"]}"#
/// );
/// let speed = AttributeInfo::parse(text)?;
/// assert_eq!(speed.attribute_count, Some(3));
/// assert_eq!(speed.attribute_types, Some(vec![AttributeKind::Property]));
/// assert_eq!(speed.render().to_string(), text);
/// let built = AttributeInfo::builder()
///     .id(iri!("https://example.org/speed"))
///     .attribute_name("speed".parse()?)
///     .attribute_count(3)
///     .attribute_types([AttributeKind::Property])
///     .type_names(["Vehicle".parse()?])
///     .build();
/// assert_eq!(built, speed);
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, bon::Builder)]
#[non_exhaustive]
pub struct AttributeInfo {
    /// `id`: the Fully Qualified Name of the attribute.
    #[builder(into)]
    pub id: Uri,
    /// `attributeName`: the name of the attribute, short where the request's context defines it.
    pub attribute_name: AttributeName,
    /// `attributeCount`: how many instances of the attribute there are.
    pub attribute_count: Option<u64>,
    /// `attributeTypes`: the kinds of the attribute's instances.
    #[builder(with = |items: impl IntoIterator<Item = AttributeKind>| items.into_iter().collect())]
    pub attribute_types: Option<Vec<AttributeKind>>,
    /// `typeNames`: the entity types whose instances have the attribute.
    #[builder(with = |items: impl IntoIterator<Item = EntityTypeName>| items.into_iter().collect())]
    pub type_names: Option<Vec<EntityTypeName>>,
    /// The document's `@context`, when it carries one.
    pub context: Option<Context>,
}

impl AttributeInfo {
    /// Reads the document.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError`] naming the member at fault.
    pub fn parse(text: &str) -> Result<Self, DocumentError> {
        Self::from_json(parse_json(text)?)
    }

    /// Writes the document in canonical member order: `id`, `type`, `attributeName`, `attributeCount`,
    /// `attributeTypes`, `typeNames`, `@context`.
    #[must_use]
    pub fn render(&self) -> RawJson {
        RawJson::from_json(Json::Object(AttributeMembers::write(
            &self.id,
            &self.attribute_name,
            self.attribute_count,
            self.attribute_types.as_deref(),
            self.type_names.as_deref(),
            self.context.as_ref(),
        )))
    }

    /// Reads the document from JSON already parsed.
    pub(crate) fn from_json(json: Json) -> Result<Self, DocumentError> {
        let members = AttributeMembers::read(json, AttributeShape::Info)?;
        Ok(Self {
            id: members.id,
            attribute_name: members.attribute_name,
            attribute_count: members.attribute_count,
            attribute_types: members.attribute_types,
            type_names: members.type_names,
            context: members.context,
        })
    }
}
