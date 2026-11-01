# Changelog

## 0.1.0

The first release under this name, in the warren-speller repository beside the PostgreSQL speller:
the code of warren-mysql-speller 0.1.1, whose changes up to then are in [its changelog][before],
with these changes:

- A statement holding `||` or `&&` is written back as read. MySQL reads `||` as OR unless the
  session's `sql_mode` has `PIPES_AS_CONCAT`; a condition joined by it was read as concatenation,
  and the respelled statement could return other rows.
- A `UNION ALL` whose arms join the common relation to values of different types or collations is
  written back as read. The union holds those values as one type and compares them as that type,
  and could lose rows.
- A grouped `SELECT` that groups by a number is written back as read. In a side's `GROUP BY` the
  number named a place in that side's select list, and MySQL refused the respelled statement.
- It reads a statement's relations, joins and conditions, and the statement's text, through
  [warren-speller-sql][sql], in MySQL's dialect and with MySQL's quotes. No respelling changes
  with it.
- It reads names by MySQL's rule, on a server whose `lower_case_table_names` is 0: a column a
  statement names is found without case by Unicode's simple case folding, where only the letters
  A to Z were compared without case; tables and table aliases compare exactly, as before. A name
  quoted with a doubled backtick inside is read with one.

[before]: https://docs.rs/crate/warren-mysql-speller/0.1.1/source/CHANGELOG.md
[sql]: https://github.com/soulstompp/warren-speller/blob/HEAD/warren-speller-sql/README.md
