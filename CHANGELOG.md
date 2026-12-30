# Changelog

## [3.1.1](https://github.com/mskvarc/ngsi-ld/compare/v3.1.0...v3.1.1) - 2026-12-30

`ParseError::position()` now gives the byte where a query goes wrong. For an invalid part of it, such as a scope, a name or a language tag, it gave the start of that part before, so the mistake in `/Madrid/#/Center` was reported at byte 0 rather than at the `#` at byte 8. Code that adds the position of the error's source to `position()` counts it twice now. The `position` field of a variant is still where the part starts.

### Changes

#### 🐛 Bug Fixes

- **query:** report the position of the wrong character inside an invalid part

#### 🧹 Chores

- update dependencies

## [3.1.0](https://github.com/mskvarc/ngsi-ld/compare/v3.0.1...v3.1.0) - 2026-12-28

A query can now be read completely while its result changes. `overlapping_pages()`, on the builder of a query of entities or of their temporal evolution, hands out every entity that matches during the whole walk exactly once, also when others are created and deleted meanwhile. A walk through the `next` links can skip some then. It reads the broker's own data, and needs a broker that orders by `id` and pages by `offset`. Either walk is a `Pages`, and one that stopped at a failed request goes on with `resume()`.

### Changes

#### 🚀 Features

- **client:** walk a query over overlapping pages

#### 🧹 Chores

- update dependencies

## [3.0.1](https://github.com/mskvarc/ngsi-ld/compare/v3.0.0...v3.0.1) - 2026-12-19

A script now matches a request written in any spelling the specification admits for it. An update that leaves out the `id` and `type` its binding already names, as a broker forwarding the update of a subscription copy does, matches its expectation, and so does a `geoQ` whose `coordinates` is written as a string rather than a JSON array.

### Changes

#### 🐛 Bug Fixes

- **scripted:** match bodies up to the spellings the specification admits

## [3.0.0](https://github.com/mskvarc/ngsi-ld/compare/v2.1.0...v3.0.0) - 2026-12-19

### Highlights

**You can test a client without a broker.** With the `scripted` feature you write down the requests your code should send and the answers it gets back, which can be the operation's own result, a problem, or a response written by hand. The script then reports the expectations nobody met and the requests nothing expected. Give it to the client as its transport and the tests need no socket. With `scripted-server` the same script listens on a real port, so it can stand in for a broker in an integration test or act as a static Context Source that a real broker forwards requests to.

**Your code can receive the notifications it subscribes to.** `receiver` runs an HTTP endpoint you can name as a subscription's notification URI, and hands you each notification with the headers it arrived with. `mqtt` does the same for notifications a broker publishes to an MQTT server, and `rumqttc` adds ready-made MQTT 5.0 and 3.1.1 connections.

**Answers compacted against your own `@context` read correctly.** If that `@context` aliases keywords, gives Core terms other names or sets a default language, earlier releases refused or misread what the broker sent back. With `linked-data` you can hand the client that context, and it reads answers and notifications the way JSON-LD does. JSON literals, language-tagged strings and values whose text doesn't fit their type also come back as written. Before, they were misread or failed the document holding them, sometimes a whole page of query results.

**The builders work the same way everywhere.** A subscription or query document takes a query as you write it, without building it first, request parameters that list attribute names take plain strings, and every operation has a builder.

### Upgrade notes

- **TLS is chosen with `rustls` or `native-tls`.** They replace `reqwest-rustls` and `reqwest-native-tls` and also set the TLS of the MQTT transports. `native-tls` doesn't turn on `reqwest` by itself, so with `default-features = false` enable both.
- **Some public types come from other crates now.** Language tags are `endonym::tag::LanguageTag` where they were `langtag`'s, `model::Duration` wraps `tempora::iso::Duration`, and jiff 1 types replace jiff 0.2 types.
- **Operations and the types that grow with the specification are `#[non_exhaustive]`.** Build each `http::operation` struct with its builder, and add a wildcard arm to matches on status enums such as `SubscriptionStatus` or `AggregationMethod`.
- **Several names changed.** `http::Endpoint` is `http::ApiEndpoint`, `Subscription::name` is `subscription_name`, `CSourceRegistration::name` is `registration_name`, `ResultsCount::Omit` is `Unspecified`, `SystemAttributes::Omit` is `Exclude`, and `Link::try_core_context()` is `Link::core_context()`, which can't fail.
- **Temporal retrieves take one `selection(...)`**, either a temporal query or `temporal_query::default_range()`.
- **`Entity::render` writes only lossless forms.** For the simplified form, use `SimplifiedEntity::from(&entity).render()`.
- **Parsing what a client sends is no longer public.** The `parse` of request documents, `http::answer` and the accessors of parsed query trees are gone.

The changes below list the rest.

### Changes

#### ⚠️ Breaking changes

- **http:** rename the broker endpoint to `ApiEndpoint`
- **model:** render an entity in a lossless form only
- **http:** build the core context link without failing
- name each subscription and registration getter as its setter
- take a language tag as a draft
- build response documents with builders
- hide the storage of collections behind their own iterators
- read HTTP and MQTT notification deliveries alike
- **http:** type the registration of a partial failure
- **client:** take the join level as a plain integer
- **http:** pair the endpoint's accept and prefer overrides
- update an entity map with its fragment
- name the tri-state choices alike
- **client:** select the instances of a temporal retrieve in one setter
- take query-language builders in the document builders
- **client:** take plain names in the list setters
- make operations and growing types non-exhaustive
- **query:** drop Join::links
- switch language tags and ranges to endonym
- read documents under their active context
- add scripted mock and notification receiver
- read durations through tempora
- keep json literals and context extras as written
- read property values written as value objects
- move to jiff 1.1 and jsonld 0.29
- read ill-typed value objects as written

#### 🚀 Features

- **model:** compare documents up to spelling
- receive notifications over MQTT
- **mock:** serve remote contexts
- keep the URI and headers of a delivered notification
- queue every notification a receiver answers
- receive projected and GeoJSON notifications
- let the notification receiver choose its replies
- let mock answers carry raw headers and a problem's own status
- let the mock server and the receiver take over a bound socket
- delay the answers of a mock server
- serve several mock scripts on one server
- let a mock script tolerate requests it does not expect
- keep every request a mock script answers

#### 🐛 Bug Fixes

- read geoquery coordinates compacted from the string form
- match the snapshot, entity map and context of a mock request
- make stuff work on 1.100.1
- read core strings written as value objects
- delete array members of fragments with the array null

#### 🔧 Refactor

- re-organize features
- rename the mock namespace to scripted

#### 📚 Documentation

- record the query-builder and tri-state conventions
- show the new builders and the default range in examples

#### 📦 Dependencies

- update pinned toolchain

#### 🏗️ Build

- warn on all unmaintained deps

#### 👷 CI

- write the regenerated changelog outside the checkout
- update workflows
- update machete

#### 🎨 Style

- code formatting

#### 🧹 Chores

- update cliff configuration
- update dependencies
- ignore the chrono unmaintained advisory

## [2.1.0](https://github.com/mskvarc/ngsi-ld/compare/v2.0.1...v2.1.0) - 2026-11-12

### Changes

#### 🐛 Bug Fixes

- stop asking for concise temporal representations
- delete the temporal example's vehicle with its evolution

#### 📚 Documentation

- add broker-backed companions to the offline examples

#### 📦 Dependencies

- bump urn-rs from 0.9.2 to 1.0.0
- bump iri-rs from 4.1.0 to 4.1.1
- bump iri-rs-static from 4.1.0 to 4.1.1
- bump iri-rs-core from 4.1.0 to 4.1.1
- bump jstrict from 0.16.1 to 0.16.2

#### 👷 CI

- open release notes with the tag message

#### 🧹 Chores

- bump version
- update dependencies

## [2.0.1](https://github.com/mskvarc/ngsi-ld/compare/v2.0.0...v2.0.1) - 2026-11-09

### Changes

#### 📚 Documentation

- link the andromeda quickstart

#### 🧹 Chores

- bump version
- update dependencies

## [2.0.0](https://github.com/mskvarc/ngsi-ld/compare/v1.3.1...v2.0.0) - 2026-11-06

### Changes

#### ⚠️ Breaking changes

- require iri-rs 4 and jsonld 0.27

#### 🚀 Features

- **http:** page temporal attribute instances with firstn, offsetn and interval links
- **http:** serve a stored context with the core context of a version
- **http:** set, remove or add query parameters of an unchecked request
- **http:** send an unchecked scope query as written
- **http:** add set attribute value operation
- **http:** add retrieve attribute value operation
- **http:** add retrieve attribute operation
- **http:** add head requests for read operations

#### 🐛 Bug Fixes

- compare uris as rfc 3986 section 6 recommends

#### 🧹 Chores

- bump version

## [1.3.1](https://github.com/mskvarc/ngsi-ld/compare/v1.3.0...v1.3.1) - 2026-10-31

### Changes

#### ⚡ Performance

- **model:** check instance dataset ids and instance ids in constant time

#### 🧹 Chores

- bump version

## [1.3.0](https://github.com/mskvarc/ngsi-ld/compare/v1.2.0...v1.3.0) - 2026-10-30

### Changes

#### 🚀 Features

- **model:** read a lone attribute body with its `@context`
- **http:** request the first and last pages a page links
- **query:** convert an entity type name into a selector type builder
- **model:** convert an entity type name into a term
- **client:** take entity selectors when creating an entity map

#### 🐛 Bug Fixes

- **http:** refuse a fragment naming an entity other than its target
- **model:** read a value object typed with the term type

#### 📚 Documentation

- **model:** say why value is exhaustive

#### 🧪 Tests

- **model:** read a json literal under an expanded term by path
- **http:** read a 207 naming the scope by its fully qualified name
- **model:** read a non-null json literal in a property value as an object
- **subscription:** read previousobject of a relationship deleted without deletedat
- **http:** read a keyvalues page answering an unchecked request
- pin the typed inputs of 1.2.0 over the wire
- **client:** send replace entity with and without its id over the wire
- **model:** pin a lone sub-attribute and a typeless concise payload in partial attribute update
- **subscription:** pin the keyvalues notification format on update and over the wire
- **client:** send a batch upsert with and without options over the wire
- **client:** send each body of partial attribute update over the wire

#### 🧹 Chores

- bump version

## [1.2.0](https://github.com/mskvarc/ngsi-ld/compare/v1.1.0...v1.2.0) - 2026-10-30

### Changes

#### ⚠️ Breaking changes

- **model:** read objecttype as a term
- **model:** hold the json null literal as a property value
- **subscription:** accept csf on a context source registration subscription
- **http:** read an ordering parameter given without orderby as asking for no ordering
- **http:** let delete attribute name a dataset by its datasetid
- **model:** let partial attribute update send a fragment that sets no value
- **http:** let a batch upsert send options=replace
- **http:** let a deletion of attribute instances send deleteall=false
- **subscription:** let a client send keyvalues as the notification format
- **evolution:** let a client choose the single-object spelling of a temporal evolution

#### 🚀 Features

- **model,http:** let a value keep the spelling it was built with
- **model:** let a temporal request record the removal of a scope
- **http,model:** keep the body of a 406 and build positions from exact numbers
- **http:** let add attributes to temporal evolution name its target
- **http:** name several entity selectors in temporal queries and entity map creations
- **client:** build an unchecked request aimed at a snapshot
- **model:** add as_str to the name types
- **query:** convert an entity type name into a type selection builder
- **model:** convert a boolean, number, object or typed value into a value
- **http:** report the success status a page or retrieval was answered with
- **http:** read the query strings of the registration, subscription, context and discovery listings
- **registration:** read the body of update entity map
- **model:** read the fragments, the clone body and the temporal bodies the crate only wrote
- **model:** let a temporal evolution record a deleted instance in a request
- **registration:** let a registration fragment leave its type out
- **http:** let replace entity leave the id out of its body

#### 🐛 Bug Fixes

- **http:** refuse an update result that leaves out a mandatory list
- **model:** read the keywords `@id` and `@type` of a request as id and type
- **model:** read a null optional member of stored context metadata as left out
- **model:** read an attribute with no instance in a temporal response
- **http:** read a comma encoded in a list of names or tokens as the separator
- **http:** let a purge limited by the attributes it drops or keeps be sent

#### 🧪 Tests

- **http:** pin a conditional serve of a stored context and its 304
- **http:** pin the unchecked road for requests the specification does not define
- **http:** cover projected entities in the temporal operations, the query by post and paging
- **http:** derive deliberately invalid subscription and registration bodies from their typed form
- **http:** cover the context of a replace attribute body
- **subscription:** cover mqtt and mqtts notification endpoints
- **http:** pin that an opaque page continuation is followed verbatim and not read as a parameter
- **model:** pin a language property with several strings for one language

#### 🧹 Chores

- bump version

## [1.1.0](https://github.com/mskvarc/ngsi-ld/compare/v1.0.0...v1.1.0) - 2026-10-24

### Changes

#### 🚀 Features

- add a way to obtain raw response body

## [1.0.0](https://github.com/mskvarc/ngsi-ld/releases/tag/v1.0.0) - 2026-10-24

Initial release.

<!-- generated by git-cliff -->
