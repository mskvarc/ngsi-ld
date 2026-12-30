use crate::query::{ParseError, geoquery::GeoRelation, language_filter::LanguageFilter, q::Query, scope_query::ScopeQuery, type_selection::TypeSelection};
use pretty_assertions::assert_eq;
use std::str::FromStr;

/// Where the text `text` of the language `T` is wrong: the byte offset, and what the text holds from there.
fn problem<T: FromStr<Err = ParseError>>(text: &str) -> (usize, &str) {
    let position = text.parse::<T>().err().unwrap().position();
    (position, text.get(position..).unwrap())
}

#[test]
fn a_wrong_scope_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<ScopeQuery>("/Ljubljana/#/Center"), (11, "#/Center"));
    assert_eq!(problem::<ScopeQuery>("/Mad rid"), (4, " rid"));
    assert_eq!(problem::<ScopeQuery>("/Madrid/1Gardens"), (8, "1Gardens"));
    assert_eq!(problem::<ScopeQuery>("/Madrid|/Ljubljana//Center"), (19, "/Center"));
    assert_eq!(problem::<ScopeQuery>("(/Madrid;/Company A)"), (17, " A)"));
    assert_eq!(problem::<ScopeQuery>("/Škofja Loka"), (8, " Loka"));
}

#[test]
fn a_wrong_scope_that_ends_too_early_is_reported_at_its_end() {
    assert_eq!(problem::<ScopeQuery>("/Madrid/"), (8, ""));
    assert_eq!(problem::<ScopeQuery>("/Madrid/|/CompanyA"), (8, "|/CompanyA"));
}

#[test]
fn a_wrong_entity_type_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<TypeSelection>("Station|Do ck"), (10, " ck"));
    assert_eq!(problem::<TypeSelection>("(Station;ex:Do ck)"), (14, " ck)"));
}

#[test]
fn a_wrong_name_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<Query>("speed>1;1bikes>2"), (8, "1bikes>2"));
    // U+0345 is alphabetic, so the name runs on over it, and belongs to the category Mark, which no name holds.
    assert_eq!(problem::<Query>("speed>1;bi\u{345}kes>2"), (10, "\u{345}kes>2"));
}

#[test]
fn a_wrong_member_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<Query>("address[ci*ty]==\"Madrid\""), (10, "*ty]==\"Madrid\""));
}

#[test]
fn a_wrong_time_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<Query>("closes==12:00:04.1234567Z"), (17, "1234567Z"));
}

#[test]
fn a_wrong_string_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<Query>("name==\"a\tb\""), (8, "\tb\""));
}

#[test]
fn a_wrong_language_tag_is_reported_at_the_character_that_makes_it_wrong() {
    assert_eq!(problem::<LanguageFilter>("sl,de DE"), (5, " DE"));
}

#[test]
fn a_part_that_is_wrong_as_a_whole_is_reported_where_it_starts() {
    assert_eq!(problem::<Query>("speed>1;date==2018-13-01"), (14, "2018-13-01"));
    assert_eq!(problem::<Query>("speed>1;name~=(a"), (14, "(a"));
    assert_eq!(problem::<LanguageFilter>("en;q=1.5"), (5, "1.5"));
    assert_eq!(problem::<GeoRelation>("near;maxDistance==0"), (18, "0"));
}

#[test]
fn a_text_outside_the_grammar_is_reported_where_it_leaves_it() {
    assert_eq!(problem::<ScopeQuery>("/Madrid;/CompanyA"), (7, ";/CompanyA"));
    assert_eq!(problem::<ScopeQuery>("(/Madrid;/CompanyA"), (0, "(/Madrid;/CompanyA"));
}
