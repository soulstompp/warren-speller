<!-- Copyright (c) 2026 Kenneth Allen Flegal -->
<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Changelog

## 0.1.0

The first release: the part of warren-speller-mysql that reads a statement on sqlparser's syntax
tree (a `SELECT`'s relations, joins and conditions, and the statement's text), as a crate of its own
that assumes no dialect. How a column compares is the caller's own type, and the caller gives the
dialect a text is read in and the quote a name is written in.

Names are compared by the server's rule, `names::Names`, which the caller gives beside the quote:
MySQL's, given `lower_case_table_names`, where columns compare without case by Unicode's simple case
folding (Unicode 17.0.0) and tables exactly under 0; or PostgreSQL's, where a name written without
quotes is folded to lower case, A to Z only, and a quoted one compares exactly. A name is read with
a quote the statement doubled inside it once, and written with each quote inside it twice.
`Names::collision` finds two names of a list the server reads as one, and `Names::compared` gives a
name as the server compares it, the name a derived schema gives a column.

The crate is `(MIT OR Apache-2.0) AND Unicode-3.0`: the case-folding table is Unicode's data,
under the Unicode License v3, in `LICENSE-UNICODE`.
