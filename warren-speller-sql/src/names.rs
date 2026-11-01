// Copyright (c) 2026 Kenneth Allen Flegal
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How a server keeps the names a statement writes, and compares them: MySQL's way and
//! PostgreSQL's.
//!
//! A name read with string literals kept as written holds its quote twice wherever the statement
//! wrote it twice. The name the server keeps holds it once, and every comparison here is of kept
//! names.

mod case_folding;

/// The version of Unicode whose simple case folding MySQL's rule folds names by.
pub use case_folding::UNICODE;

use sqlparser::ast::Ident;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// What a name names, which decides how a server compares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// A column, an index, a column alias or a user variable.
    Column,
    /// A table, a database, a table alias, a derived table's alias or a WITH query.
    Table,
}

/// How a server keeps names and compares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// MySQL's: a name is kept as written. Columns, indexes, column aliases and user variables
    /// are compared without case, each character folded by Unicode's simple case folding, one
    /// character to one. Tables, databases, table aliases and WITH queries are compared exactly
    /// where `lower_case_table_names` is 0, as on Linux by default, and folded where it is not.
    MySql { lower_case_table_names: u8 },
    /// PostgreSQL's: a name written without quotes is kept in lower case, the letters A to Z and
    /// no others folded, as in a database whose encoding is multi-byte; a quoted name is kept as
    /// written. Either is kept to its first 63 bytes, and names are compared as kept, byte for
    /// byte.
    Postgres,
}

/// The most bytes of a name PostgreSQL keeps.
const KEPT_BYTES: usize = 63;

impl Names {
    /// The name an identifier names, as the server keeps it.
    pub fn kept(&self, written: &Ident) -> String {
        let name = match written.quote_style {
            Some(q @ ('"' | '`' | '\'')) => undoubled(&written.value, q),
            Some(_) => written.value.clone(),
            None => match self {
                Names::MySql { .. } => written.value.clone(),
                Names::Postgres => written.value.to_ascii_lowercase(),
            },
        };
        match self {
            Names::MySql { .. } => name,
            Names::Postgres => clipped(name),
        }
    }

    /// Whether two names, each as the server keeps it, name one thing of the kind given.
    pub fn same(&self, named: Named, a: &str, b: &str) -> bool {
        self.compared(named, a) == self.compared(named, b)
    }

    /// The first two of `names`, each as the server keeps it, that the server reads as one name of
    /// the kind given, in the order given; none where every name is its own.
    pub fn collision<'a>(
        &self,
        named: Named,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Option<(&'a str, &'a str)> {
        let mut seen: BTreeMap<Cow<'a, str>, &'a str> = BTreeMap::new();
        for name in names {
            let compared = self.compared(named, name);
            if let Some(first) = seen.get(&compared) {
                return Some((first, name));
            }
            seen.insert(compared, name);
        }
        None
    }

    /// A kept name as the server compares it: two names are one where these are equal. Under
    /// MySQL's rule a column's is the name case folded, and a table's is the name itself where
    /// `lower_case_table_names` is 0, case folded where it is not; under PostgreSQL's, the name.
    pub fn compared<'a>(&self, named: Named, name: &'a str) -> Cow<'a, str> {
        match (self, named) {
            (Names::Postgres, _)
            | (
                Names::MySql {
                    lower_case_table_names: 0,
                },
                Named::Table,
            ) => Cow::Borrowed(name),
            (Names::MySql { .. }, _) => Cow::Owned(case_folded(name)),
        }
    }
}

/// A name folded by Unicode's simple case folding, character by character.
fn case_folded(name: &str) -> String {
    name.chars().map(case_folded_char).collect()
}

/// A character folded by Unicode's simple case folding.
fn case_folded_char(c: char) -> char {
    match case_folding::PAIRS.binary_search_by_key(&c, |&(from, _)| from) {
        Ok(at) => case_folding::PAIRS[at].1,
        Err(_) => c,
    }
}

/// A quoted name's text with each quote it holds twice written once.
fn undoubled(value: &str, quote: char) -> String {
    value.replace(&format!("{quote}{quote}"), &quote.to_string())
}

/// A name to write between quotes: each quote it holds written twice.
pub(crate) fn doubled(name: &str, quote: char) -> String {
    name.replace(quote, &format!("{quote}{quote}"))
}

/// A name cut to the bytes PostgreSQL keeps, never inside a character.
fn clipped(mut name: String) -> String {
    if name.len() > KEPT_BYTES {
        let mut end = KEPT_BYTES;
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        name.truncate(end);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character of the Basic Multilingual Plane, surrogates aside.
    fn plane() -> impl Iterator<Item = char> {
        (0u32..=0xFFFF).filter_map(char::from_u32)
    }

    #[test]
    fn the_table_is_in_order_and_folds_each_character_to_another() {
        assert_eq!(UNICODE, "17.0.0");
        for pair in case_folding::PAIRS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{:?} before {:?}", pair[0], pair[1]);
        }
        for (from, to) in case_folding::PAIRS {
            assert_ne!(from, to);
        }
    }

    #[test]
    fn every_character_of_the_plane_case_folds_to_one_character_that_folds_to_itself() {
        let mut moved = 0;
        for c in plane() {
            let once = case_folded(&c.to_string());
            assert_eq!(once.chars().count(), 1, "{c:?} folds to {once:?}");
            assert_eq!(
                case_folded(&once),
                once,
                "{c:?} folds to {once:?}, and that folds again"
            );
            if once != c.to_string() {
                moved += 1;
            }
        }
        let in_plane = case_folding::PAIRS
            .iter()
            .filter(|(from, _)| (*from as u32) <= 0xFFFF)
            .count();
        assert_eq!(moved, in_plane);
        assert!(moved > 1000, "{moved} characters of the plane folded");
    }

    #[test]
    fn names_are_case_folded_by_unicodes_simple_case_folding() {
        assert_eq!(case_folded("ABCxyz_09"), "abcxyz_09");
        assert_eq!(case_folded("STRASSE"), "strasse");
        assert_eq!(case_folded("Straße"), "straße");
        assert_eq!(case_folded("\u{1E9E}"), "ß");
        assert_eq!(case_folded("\u{212A}"), "k");
        assert_eq!(case_folded("\u{17F}"), "s");
        assert_eq!(case_folded("ΣΑΣ"), "σασ");
        assert_eq!(case_folded("ς"), "σ");
        assert_eq!(case_folded("İ"), "İ");
        assert_eq!(case_folded("ı"), "ı");
        assert_eq!(case_folded("Ꭰ"), "Ꭰ");
        assert_eq!(case_folded("ꭰ"), "Ꭰ");
        assert_eq!(case_folded("ÉCOLE"), "école");
    }

    #[test]
    fn a_name_is_kept_once_its_doubled_quote_is_written_once() {
        let mysql = Names::MySql {
            lower_case_table_names: 0,
        };
        assert_eq!(mysql.kept(&Ident::with_quote('`', "a``b")), "a`b");
        assert_eq!(mysql.kept(&Ident::with_quote('`', "a````b")), "a``b");
        assert_eq!(mysql.kept(&Ident::with_quote('`', "c\"d")), "c\"d");
        assert_eq!(mysql.kept(&Ident::new("Orders")), "Orders");
        assert_eq!(mysql.kept(&Ident::with_quote('`', "Orders")), "Orders");
        let pg = Names::Postgres;
        assert_eq!(pg.kept(&Ident::with_quote('"', "a\"\"b")), "a\"b");
        assert_eq!(pg.kept(&Ident::with_quote('"', "Foo")), "Foo");
        assert_eq!(pg.kept(&Ident::new("Foo")), "foo");
        assert_eq!(pg.kept(&Ident::new("FOO_Bar9")), "foo_bar9");
        assert_eq!(pg.kept(&Ident::new("ÉCOLE")), "École");
    }

    #[test]
    fn postgresql_keeps_the_first_63_bytes_of_a_name_and_never_part_of_a_character() {
        let pg = Names::Postgres;
        let long = "x".repeat(70);
        assert_eq!(pg.kept(&Ident::new(&long)), "x".repeat(63));
        assert_eq!(pg.kept(&Ident::with_quote('"', &long)), "x".repeat(63));
        let wide = format!("{}é", "x".repeat(62));
        assert_eq!(wide.len(), 64);
        assert_eq!(pg.kept(&Ident::with_quote('"', &wide)), "x".repeat(62));
        let fits = format!("{}é", "x".repeat(61));
        assert_eq!(pg.kept(&Ident::with_quote('"', &fits)), fits);
        let a = format!("{}a", "x".repeat(63));
        let b = format!("{}b", "x".repeat(63));
        assert!(pg.same(
            Named::Table,
            &pg.kept(&Ident::new(&a)),
            &pg.kept(&Ident::new(&b))
        ));
        let mysql = Names::MySql {
            lower_case_table_names: 0,
        };
        assert_eq!(mysql.kept(&Ident::new(&long)), long);
    }

    #[test]
    fn mysql_compares_columns_without_case_and_tables_as_lower_case_table_names_says() {
        for lctn in [0, 1] {
            let mysql = Names::MySql {
                lower_case_table_names: lctn,
            };
            assert!(mysql.same(Named::Column, "Id", "ID"));
            assert!(mysql.same(Named::Column, "café", "CAFÉ"));
            assert!(mysql.same(Named::Column, "k", "\u{212A}"));
            assert!(!mysql.same(Named::Column, "ß", "ss"));
            assert!(!mysql.same(Named::Column, "café", "cafe"));
            assert!(!mysql.same(Named::Column, "a", "b"));
            assert_eq!(mysql.same(Named::Table, "Orders", "orders"), lctn == 1);
            assert_eq!(mysql.same(Named::Table, "ÉCOLE", "école"), lctn == 1);
            assert!(mysql.same(Named::Table, "orders", "orders"));
            assert!(!mysql.same(Named::Table, "orders", "order"));
        }
    }

    #[test]
    fn a_name_as_compared_is_folded_where_the_server_folds_it() {
        for lctn in [0, 1, 2] {
            let mysql = Names::MySql {
                lower_case_table_names: lctn,
            };
            assert_eq!(mysql.compared(Named::Column, "ID"), "id");
            assert_eq!(mysql.compared(Named::Column, "Straße"), "straße");
            let table = mysql.compared(Named::Table, "Orders");
            assert_eq!(table, if lctn == 0 { "Orders" } else { "orders" });
        }
        for named in [Named::Column, Named::Table] {
            assert_eq!(Names::Postgres.compared(named, "Orders"), "Orders");
        }
    }

    #[test]
    fn postgresql_compares_names_as_kept() {
        let pg = Names::Postgres;
        for named in [Named::Column, Named::Table] {
            assert!(pg.same(named, "foo", "foo"));
            assert!(!pg.same(named, "Foo", "foo"));
            assert!(!pg.same(named, "FOO", "Foo"));
        }
        let read = |id: Ident| pg.kept(&id);
        assert!(pg.same(
            Named::Column,
            &read(Ident::new("FOO")),
            &read(Ident::with_quote('"', "foo"))
        ));
        assert!(!pg.same(
            Named::Column,
            &read(Ident::new("FOO")),
            &read(Ident::with_quote('"', "FOO"))
        ));
    }

    #[test]
    fn a_name_that_folds_to_another_of_its_kind_is_found() {
        let mysql = Names::MySql {
            lower_case_table_names: 0,
        };
        assert_eq!(
            mysql.collision(Named::Column, ["Name", "id", "NAME"]),
            Some(("Name", "NAME"))
        );
        assert_eq!(
            mysql.collision(Named::Column, ["k", "x", "\u{212A}"]),
            Some(("k", "\u{212A}"))
        );
        assert_eq!(
            mysql.collision(Named::Column, ["ß", "\u{1E9E}"]),
            Some(("ß", "\u{1E9E}"))
        );
        assert_eq!(mysql.collision(Named::Column, ["ß", "ss", "SS2"]), None);
        assert_eq!(mysql.collision(Named::Column, ["café", "cafe"]), None);
        assert_eq!(mysql.collision(Named::Column, Vec::<&str>::new()), None);
        assert_eq!(mysql.collision(Named::Table, ["Orders", "orders"]), None);
        let folded = Names::MySql {
            lower_case_table_names: 1,
        };
        assert_eq!(
            folded.collision(Named::Table, ["Orders", "items", "orders"]),
            Some(("Orders", "orders"))
        );
        let pg = Names::Postgres;
        assert_eq!(pg.collision(Named::Column, ["Foo", "foo"]), None);
        assert_eq!(
            pg.collision(Named::Column, ["foo", "bar", "foo"]),
            Some(("foo", "foo"))
        );
    }

    #[test]
    fn a_name_written_between_quotes_holds_each_quote_twice() {
        assert_eq!(doubled("a\"b", '"'), "a\"\"b");
        assert_eq!(doubled("a\"\"b", '"'), "a\"\"\"\"b");
        assert_eq!(doubled("a`b", '`'), "a``b");
        assert_eq!(doubled("a\"b", '`'), "a\"b");
        assert_eq!(undoubled(&doubled("a\\\"b", '"'), '"'), "a\\\"b");
    }
}
