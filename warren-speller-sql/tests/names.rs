// Copyright (c) 2026 Kenneth Allen Flegal
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What a statement reads, compared by MySQL's rule for names and by PostgreSQL's.

use warren_speller_sql::names::Names;
use warren_speller_sql::relations::{
    aggregate, column_at, connected, function_name, qualified, reads_table, relations_of,
    tables_read, times_read, Aggregate, Out, Rel, Shape, What,
};
use warren_speller_sql::sqlparser::ast::{Expr, Ident, SelectItem, SetExpr, TableFactor};
use warren_speller_sql::sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect};
use warren_speller_sql::text;

const MYSQL: Names = Names::MySql {
    lower_case_table_names: 0,
};
const MYSQL_FOLDED: Names = Names::MySql {
    lower_case_table_names: 1,
};
const PG: Names = Names::Postgres;

fn dialect(names: Names) -> Box<dyn Dialect> {
    match names {
        Names::MySql { .. } => Box::new(MySqlDialect {}),
        Names::Postgres => Box::new(PostgreSqlDialect {}),
    }
}

/// The relations of a FROM written in the server's dialect, each with the columns given, as the
/// server keeps their names.
fn from(names: Names, items: &str, columns: &[&[&str]]) -> Vec<Rel<()>> {
    let q = text::parse_query(&*dialect(names), &format!("SELECT 1 FROM {items}")).unwrap();
    let SetExpr::Select(s) = *q.body else {
        panic!("{items}")
    };
    s.from
        .iter()
        .zip(columns)
        .map(|(twj, cols)| {
            let factor = twj.relation.clone();
            let TableFactor::Table { name, alias, .. } = &factor else {
                panic!("{items}")
            };
            let written: Vec<Ident> = name
                .0
                .iter()
                .map(|p| p.as_ident().unwrap().clone())
                .collect();
            let qualifier = match alias {
                Some(a) => a.name.clone(),
                None => written.last().unwrap().clone(),
            };
            Rel {
                aliased: alias.is_some(),
                qualifier,
                what: What::Table(names.kept(written.last().unwrap())),
                written,
                shape: Shape {
                    columns: cols
                        .iter()
                        .map(|c| Out {
                            name: Some(c.to_string()),
                            not_null: true,
                            kind: Some(()),
                        })
                        .collect(),
                    unique: Vec::new(),
                },
                listed: vec![true; cols.len()],
                factor,
            }
        })
        .collect()
}

fn expr(names: Names, text: &str) -> Expr {
    text::parse_expr(&*dialect(names), text).unwrap_or_else(|| panic!("{text}"))
}

fn at(names: Names, rels: &[Rel<()>], e: &str) -> Option<(usize, usize)> {
    column_at(&expr(names, e), rels, names)
}

#[test]
fn a_column_is_found_by_its_name_as_each_server_compares_columns() {
    for names in [MYSQL, MYSQL_FOLDED] {
        let rels = from(names, "orders", &[&["Id", "café", "Straße", "a`b"]]);
        assert_eq!(at(names, &rels, "ID"), Some((0, 0)));
        assert_eq!(at(names, &rels, "`id`"), Some((0, 0)));
        assert_eq!(at(names, &rels, "CAFÉ"), Some((0, 1)));
        assert_eq!(at(names, &rels, "cafe"), None);
        assert_eq!(at(names, &rels, "STRASSE"), None);
        assert_eq!(at(names, &rels, "straße"), Some((0, 2)));
        assert_eq!(at(names, &rels, "`A``B`"), Some((0, 3)));
        assert_eq!(at(names, &rels, "orders.iD"), Some((0, 0)));
    }
    let rels = from(PG, "orders", &[&["id", "Name", "café", "a\"b"]]);
    assert_eq!(at(PG, &rels, "ID"), Some((0, 0)));
    assert_eq!(at(PG, &rels, "\"id\""), Some((0, 0)));
    assert_eq!(at(PG, &rels, "\"ID\""), None);
    assert_eq!(at(PG, &rels, "name"), None);
    assert_eq!(at(PG, &rels, "\"Name\""), Some((0, 1)));
    assert_eq!(at(PG, &rels, "café"), Some((0, 2)));
    assert_eq!(at(PG, &rels, "CAFÉ"), None);
    assert_eq!(at(PG, &rels, "\"a\"\"b\""), Some((0, 3)));
    assert_eq!(at(PG, &rels, "orders.\"Name\""), Some((0, 1)));
}

#[test]
fn a_qualifier_is_compared_as_each_server_compares_tables() {
    let tables = |names| {
        from(
            names,
            "Orders, items AS I, shop.Parts",
            &[&["id"], &["id"], &["id"]],
        )
    };
    let (mysql, folded) = (tables(MYSQL), tables(MYSQL_FOLDED));
    for (e, exact, without_case) in [
        ("Orders.id", Some((0, 0)), Some((0, 0))),
        ("orders.id", None, Some((0, 0))),
        ("`Orders`.id", Some((0, 0)), Some((0, 0))),
        ("I.id", Some((1, 0)), Some((1, 0))),
        ("i.id", None, Some((1, 0))),
        ("items.id", None, None),
        ("shop.Parts.id", Some((2, 0)), Some((2, 0))),
        ("SHOP.parts.id", None, Some((2, 0))),
    ] {
        assert_eq!(at(MYSQL, &mysql, e), exact, "{e}, lower_case_table_names 0");
        assert_eq!(
            at(MYSQL_FOLDED, &folded, e),
            without_case,
            "{e}, lower_case_table_names 1"
        );
    }
    let pg = from(
        PG,
        "Orders, items AS \"I\", shop.Parts, \"Lines\"",
        &[&["id"], &["id"], &["id"], &["id"]],
    );
    for (e, found) in [
        ("orders.id", Some((0, 0))),
        ("ORDERS.id", Some((0, 0))),
        ("\"orders\".id", Some((0, 0))),
        ("\"Orders\".id", None),
        ("\"I\".id", Some((1, 0))),
        ("I.id", None),
        ("SHOP.PARTS.id", Some((2, 0))),
        ("shop.\"Parts\".id", None),
        ("\"Lines\".id", Some((3, 0))),
        ("lines.id", None),
    ] {
        assert_eq!(at(PG, &pg, e), found, "{e}");
    }
}

#[test]
fn the_relations_a_condition_reads_are_found_by_each_servers_rule() {
    let rels = |names| from(names, "orders AS o, items AS I", &[&["id"], &["order_id"]]);
    let cond = |names, text| vec![expr(names, text)];
    let (m, f) = (rels(MYSQL), rels(MYSQL_FOLDED));
    let c = cond(MYSQL, "o.id = i.order_id");
    assert_eq!(
        relations_of(&c[0], &m, MYSQL)
            .into_iter()
            .collect::<Vec<_>>(),
        [0]
    );
    assert!(!connected(&[0, 1], &c, &m, MYSQL));
    assert_eq!(
        relations_of(&c[0], &f, MYSQL_FOLDED)
            .into_iter()
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert!(connected(&[0, 1], &c, &f, MYSQL_FOLDED));
    let pg = from(PG, "orders AS o, items AS \"I\"", &[&["id"], &["order_id"]]);
    let c = cond(PG, "O.ID = \"I\".order_id");
    assert_eq!(
        relations_of(&c[0], &pg, PG).into_iter().collect::<Vec<_>>(),
        [0, 1]
    );
    assert!(connected(&[0, 1], &c, &pg, PG));
    let c = cond(PG, "o.id = i.order_id");
    assert_eq!(
        relations_of(&c[0], &pg, PG).into_iter().collect::<Vec<_>>(),
        [0]
    );
    assert!(!connected(&[0, 1], &c, &pg, PG));
}

#[test]
fn a_table_read_is_counted_by_each_servers_rule() {
    let q = text::parse_query(
        &MySqlDialect {},
        "SELECT 1 FROM Orders JOIN orders ON 1 = 1 WHERE EXISTS (SELECT 1 FROM ORDERS) \
         AND EXISTS (SELECT 1 FROM `a``b`)",
    )
    .unwrap();
    assert_eq!(times_read(&q, "orders", MYSQL), 1);
    assert_eq!(times_read(&q, "orders", MYSQL_FOLDED), 3);
    assert!(reads_table(&q, "ORDERS", MYSQL));
    assert!(!reads_table(&q, "oRDERS", MYSQL));
    assert!(reads_table(&q, "oRDERS", MYSQL_FOLDED));
    assert_eq!(times_read(&q, "a`b", MYSQL), 1);
    assert_eq!(
        tables_read(&q, MYSQL).into_iter().collect::<Vec<_>>(),
        ["ORDERS", "Orders", "a`b", "orders"]
    );
    let q = text::parse_query(
        &PostgreSqlDialect {},
        "SELECT 1 FROM Orders JOIN \"Orders\" ON true WHERE EXISTS (SELECT 1 FROM ORDERS) \
         AND EXISTS (SELECT 1 FROM \"a\"\"b\")",
    )
    .unwrap();
    assert_eq!(times_read(&q, "orders", PG), 2);
    assert_eq!(times_read(&q, "Orders", PG), 1);
    assert!(!reads_table(&q, "ORDERS", PG));
    assert!(reads_table(&q, "a\"b", PG));
    assert_eq!(
        tables_read(&q, PG).into_iter().collect::<Vec<_>>(),
        ["Orders", "a\"b", "orders"]
    );
}

#[test]
fn a_function_is_named_as_each_server_names_it() {
    let call = |names, text| match expr(names, text) {
        Expr::Function(f) => f,
        e => panic!("{e}"),
    };
    let f = call(MYSQL, "count(*)");
    assert_eq!(function_name(&f, MYSQL).as_deref(), Some("COUNT"));
    assert!(matches!(aggregate(&f, MYSQL), Some(Aggregate::CountRows)));
    assert!(matches!(
        aggregate(&call(MYSQL, "Sum(x)"), MYSQL),
        Some(Aggregate::Sum(_))
    ));
    let f = call(PG, "COUNT(*)");
    assert_eq!(function_name(&f, PG).as_deref(), Some("count"));
    assert!(matches!(aggregate(&f, PG), Some(Aggregate::CountRows)));
    let f = call(PG, "\"count\"(x)");
    assert_eq!(function_name(&f, PG).as_deref(), Some("count"));
    assert!(matches!(aggregate(&f, PG), Some(Aggregate::Count(_))));
    let f = call(PG, "\"COUNT\"(x)");
    assert_eq!(function_name(&f, PG).as_deref(), Some("COUNT"));
    assert!(aggregate(&f, PG).is_none());
    assert!(matches!(
        aggregate(&call(PG, "Max(x)"), PG),
        Some(Aggregate::Max(_))
    ));
}

#[test]
fn a_name_written_reads_back_as_the_name() {
    let names_to_write = [
        "id", "Id", "ID", "select", "x_1", "1x", "a b", "café", "a\"b", "a\"\"b", "a\\\"b", "a`b",
        "a``b", "a\\`b",
    ];
    for (names, quote) in [(MYSQL, '`'), (PG, '"')] {
        for name in names_to_write {
            let written = text::ident(name, quote);
            let q = text::parse_query(&*dialect(names), &format!("SELECT {written} FROM t"))
                .unwrap_or_else(|| panic!("{written}"));
            let SetExpr::Select(s) = *q.body else {
                panic!("{written}")
            };
            let [SelectItem::UnnamedExpr(Expr::Identifier(read))] = s.projection.as_slice() else {
                panic!("{written}")
            };
            assert_eq!(names.kept(read), name, "{name:?} written {written}");
        }
        assert_eq!(text::ident("order_id", quote).quote_style, None);
        assert_eq!(text::ident("Order_id", quote).quote_style, Some(quote));
    }
}

#[test]
fn a_reference_is_written_as_each_server_reads_it() {
    let written = |names, rels: &[Rel<()>], e: &str, quote| {
        qualified(&expr(names, e), rels, quote, names)
            .map(|e| e.to_string())
            .unwrap_or_else(|| "none".to_string())
    };
    let mysql = from(MYSQL, "orders AS o", &[&["Id", "a`b"]]);
    assert_eq!(written(MYSQL, &mysql, "id + 1", '`'), "o.Id + 1");
    assert_eq!(written(MYSQL, &mysql, "`ID`", '`'), "o.`Id`");
    assert_eq!(written(MYSQL, &mysql, "`A``B`", '`'), "o.`a``b`");
    let pg = from(PG, "orders AS \"O\"", &[&["Id", "id2", "a\"b", "select"]]);
    for (e, out) in [
        ("\"Id\"", "\"O\".\"Id\""),
        ("\"O\".\"Id\"", "\"O\".\"Id\""),
        ("\"id2\"", "\"O\".id2"),
        ("ID2 + 1", "\"O\".id2 + 1"),
        ("\"a\"\"b\"", "\"O\".\"a\"\"b\""),
        ("\"select\"", "\"O\".\"select\""),
        ("id", "none"),
    ] {
        let out_text = written(PG, &pg, e, '"');
        assert_eq!(out_text, out, "{e}");
        if out != "none" {
            assert_eq!(
                at(PG, &pg, &out_text).map(|(_, c)| c),
                at(PG, &pg, e).map(|(_, c)| c),
                "{out_text} read back"
            );
        }
    }
}
