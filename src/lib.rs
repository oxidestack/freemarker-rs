//! A port of Apache FreeMarker 2.3.32, faithful to its parse errors and (with the engine) its
//! rendering output.
//!
//! [`parse`] reads a template as `new Template(name, sourceName, reader, cfg)` does: the token manager and parser
//! JavaCC generates from upstream's `FTL.jj` ([`lexer`], [`parser`]), the post-parse white-space stripping
//! ([`cleanup`]), and FreeMarker's `ParseException` messages ([`error`]). See the README.

pub mod ast;
pub mod beans;
#[rustfmt::skip]
pub mod builtins;
mod cleanup;
pub mod date_util;
pub mod engine;
pub mod error;
#[rustfmt::skip]
mod jj;
pub mod lexer;
pub mod model;
pub mod number;
pub mod parser;
pub mod string_util;

pub use ast::{Element, ElementKind, Expr, ExprKind, Loc, OutputFormat};
pub use engine::error::TemplateError;
pub use engine::{Configuration, Environment, TemplateLoader};
pub use error::ParseError;
pub use parser::{ParserConfig, TagSyntax, Template, parse};
