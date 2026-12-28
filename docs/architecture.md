# Architecture

`ngsi-ld` is the client side of NGSI-LD v1.9.1 (ETSI GS CIM 009): its documents, its query languages and every operation of its HTTP API. It also receives the notifications a broker sends, and scripts canned answers, as a broker for testing a client or as a static context source.

## The Specification Decides

Where the specification and anything else disagree, the specification wins. The OpenAPI document is only a checklist, and no code is generated from it. The golden tests use the Annex C examples ETSI publishes. The crate doesn't work around any broker: the decoder is lenient only where the specification leaves room. An operation that runs into a broker's deviation fails, so only conformant brokers are supported. Handling the known quirks of a named broker is planned, but its design isn't settled yet.

## Requests and Responses Are Separate Types

Every entity and attribute type has a direction. You send `Input` and `Patch` documents and get `Output` documents back. Members only a broker writes, like `createdAt` or `instanceId`, exist on `Output` alone, so a request can't carry them. The NGSI-LD Null is limited the same way. `into_input()` turns a retrieved entity into one you can send back.

## Representations

Normalized and concise lose nothing, so one `Entity` type reads and writes both. Simplified keeps only values, so it is a separate type, `SimplifiedEntity`, and a simplified query returns it. GeoJSON wraps these types in a `Feature`. A projection that drops `id` or `type` gives you `Entity<Output, Projected>`.

## Comparing Documents

`==` compares documents as written, so a document read and written back equals itself. A broker may answer with another spelling of the same value: a timestamp with other fraction digits, a number with another lexical form, a single type where an array of one was sent. `model::Equivalent` compares documents up to the spellings the specification reads as the same, so a client can check an answer against what it wrote.

## Documents Under a User `@context`

The readers read members and values as the core context names and writes them. A broker compacts what it answers against the `@context` of the request, so a user context with keyword aliases, other terms for core IRIs, a default language or base direction, or type and container mappings writes the same document another way. With `linked-data`, `ActiveContext::core_spelling` reads such a document as JSON-LD reads it under its active context and writes it in the core spelling, keeping its structure. `Client::with_active_context`, `ResponseContext::with_active_context` and `receiver::Listener::active_context` read answers and notifications that way.

## Validation

Validated types can't hold invalid values. Builders take plain strings and numbers, refuse to compile without required members, and report every remaining problem at once from `build()`.

## Walking a Result

A broker cuts a result into pages, and the result may change between two of them (clause 5.5.9.1). `Client::pages` goes through the `next` links a broker sends. When an entity is deleted meanwhile, the ones after it move up, and a walk through the links steps over one that nobody touched. That is what the specification describes, so the walk stays the plain one.

`overlapping_pages()`, on the query builders, reads such a result completely with nothing but the parameters of the specification. It orders the entities by `id`, the one member that never changes, and asks for each page by its `offset`, a few entities before the end of the last one. Its one rule is that a page has to hold an entity handed out before, or start at the beginning: then no entity lies between the two pages. Otherwise it asks again from further back. It never trusts a sign that the result is over: a page may be short because a broker bounds the size of a body, a broker may link no page, and a page past the end may be empty or hold the last entity (Table 6.3.10-2). It ends at a page that holds the last entity handed out and nothing new, asked for from that entity on. When the pages do not lead on, because a broker does not page by `offset` for example, the walk ends with an error rather than a shorter result. What it cannot see is a broker that accepts the ordering and ignores it, so whether a broker applies `orderBy` has to be known.

Both walks are a `client::Pages`, so code that writes a result out takes either. A failed request stops a walk without losing its place, and `resume()` lets it go on: when to try again is the caller's to decide.

## Invalid Documents on Purpose

To test that a broker rejects bad input, the `http` module has a separate path that starts from a valid document or request and lets you break it. `client.send_unchecked` sends it. The strict API never accepts these values.

## Scripted Answers

A `scripted::Script` lists the requests it expects and the answers it gives them. Each answer is the outcome of its operation, written as the inverse of how the operation reads it, so a client reads back what was scripted, but for what it takes from its own request, such as the tenant of a page, for the `Link` lines a page could not read, which are not written, and for the `@context` an answer gives a document. The `@context` of a body is the one of the request it answers: the `@context` of the request's body when a POST, PATCH or PUT sends it as `application/ld+json`, else the context link of its `Link`, else the core context. Where it goes depends on the body. A JSON body of documents, one or an array of them, carries it in a `Link` naming it alone, beside `application/json`; it carries it as the last member of each document instead, as `application/ld+json`, when the request's `Accept` prefers `application/ld+json`, when another document of the array carries an `@context` of its own, or when no `Link` can name it, and the documents read back keep it. A GeoJSON Feature or FeatureCollection carries it as its last member, unless the request's `Prefer` asks for `body=json` and a `Link` can name it, in which case the `Link` carries it; the Features of a FeatureCollection carry none of their own, and a script refuses a page whose Features do. A body with no place for an `@context`, an empty array, a value-only attribute fragment or the metadata of stored contexts, carries it in a `Link` naming it alone, or not at all when no `Link` can name it. A body that carries an `@context` of its own keeps it and gets no context link. A script is a `Transport`, so a `Client` sends through it with no socket. With `scripted-server`, a `scripted::Server` runs it on a socket, as a scripted broker or as a static context source that a broker forwards requests to. A received request is compared with the request of an expectation in a canonical form: a query-language value is parsed and printed again, a body's `geoQ` is read as a geoquery and written again, and a member of the body that the operation's binding implies, which `BuildsRequest::implied_members` names, such as the `id` and `type` an update writes, is compared only when the received body writes it. `verify` reports the expectations not called as often as they ask and every request no expectation matched.

`scripted::RemoteContexts` serve the context documents an `@context` references, each at a path below a base URL or at every path below a prefix, for a broker or a client to download. A path is answered with a context document, with the media type and header fields given to it, or with an unchecked answer such as an HTML page or a redirection, and with several answers in turn when it changes after its first download. Serving again at a path replaces what it serves, while it is served, and `downloads` counts the downloads of a path. Remote contexts are a `Transport` too, so a client loads remote contexts from them with no socket, and a `scripted::Server` serves them beside scripts, each below a root of its own.

## Receiving Notifications

`http::NotificationDelivery` reads a notification request that the caller's own HTTP server received. With `receiver`, a `receiver::Listener` serves a socket itself and yields each notification it reads, with the tenant, the `@context` and the `receiverInfo` headers of the request that carried it.

A subscription whose endpoint is an `mqtt` or `mqtts` URI gets its notifications through an MQTT server, each the body of an MQTT notification message, `subscription::MqttNotification`, whose metadata stands for the header fields and reads as `http::NotificationDelivery` does; it needs `http`, as its metadata has the syntax of HTTP header fields. With `mqtt`, a `mqtt::Receiver` subscribes to the topic through an `mqtt::Transport` and yields each notification it reads, with the message that carried it and its metadata. A transport is any MQTT client: it subscribes, waits for the acknowledgement and moves messages, and owns the connection and the version of MQTT, so the receiver reads the same whatever client sends them; `rumqttc` provides transports over its MQTT 5.0 and MQTT 3.1.1 clients. The `MQTT-QoS` and `MQTT-Version` settings of an endpoint are typed on `subscription::Endpoint` and need no feature.

## Layers

`model` is the data model, and `query` adds the query languages. `subscription`, `registration` and `snapshot` hold those documents. The `http` feature adds the HTTP binding and the client, `linked-data` adds JSON-LD processing, `scripted` and `scripted-server` add the scripted endpoint and remote contexts and their server, `receiver` adds the receiver of notifications, and `mqtt` and `rumqttc` add the receiver of notifications over MQTT and its transports. Lower layers never depend on higher ones, so the data model knows nothing about HTTP.

All headers are set in one request pipeline. Every public item has exactly one path, `<module>::Item` or `<module>::builders::Item`, and the crate root re-exports nothing.

## What We Left Out

- Code generated from the OpenAPI document.
- One type for both requests and responses.
- Guessing an attribute's kind from its shape.
- Strings for structured values like `q`, unit codes, dataset ids or timestamps.
- A flag that switches the representation.
- Optional setters that take an `Option`.
- Headers set separately by each operation.
- A required HTTP client or async runtime.
- A prelude or re-exports at the crate root.
- Errors as strings.
