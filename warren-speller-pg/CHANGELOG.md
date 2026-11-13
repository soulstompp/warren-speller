# Changelog

## 0.1.0

The first release under this name, in the warren-speller repository beside the MySQL speller: the
code of warren-pg-speller 0.1.2, whose changes up to then are in [its changelog][before]. The one
line that names the crate changes with it: a respelling that fails is logged at `DEBUG1` as
`warren-speller-pg: planned as written, the respelling failed: <message>`.

It builds for PostgreSQL 14 to 19, with a feature for each (`pg14` to `pg19`, `pg18` the default),
and its laws pass on each: on 14 to 18, and on 19's release candidate, 19rc1. On 19 it reads a
column's dropped flag through the method PostgreSQL 19 gives it.

[before]: https://docs.rs/crate/warren-pg-speller/0.1.2/source/CHANGELOG.md
