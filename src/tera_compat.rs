//! JSON-shaped Tera filters and functions on Tera 2.
//!
//! The helpers take values as `serde_json::Value` and run through
//! rustango's adapter (`adapt_filter` / `adapt_function`); this only adds
//! `is_safe`, which the adapter's closures cannot carry.

use std::collections::HashMap;

use rustango::templates::extensions::{adapt_filter, adapt_function, Result};
use serde_json::Value;
use tera::Tera;

/// A template function over JSON arguments.
pub trait Function: Send + Sync + 'static {
    /// Run the function.
    ///
    /// # Errors
    /// A message the template render reports.
    fn call(&self, args: &HashMap<String, Value>) -> Result<Value>;

    /// Whether the output is trusted HTML (not escaped).
    fn is_safe(&self) -> bool {
        false
    }
}

impl<F> Function for F
where
    F: Fn(&HashMap<String, Value>) -> Result<Value> + Send + Sync + 'static,
{
    fn call(&self, args: &HashMap<String, Value>) -> Result<Value> {
        self(args)
    }
}

/// A template filter over a JSON value.
pub trait Filter: Send + Sync + 'static {
    /// Run the filter.
    ///
    /// # Errors
    /// A message the template render reports.
    fn filter(&self, value: &Value, args: &HashMap<String, Value>) -> Result<Value>;

    /// Whether the output is trusted HTML (not escaped).
    fn is_safe(&self) -> bool {
        false
    }
}

impl<F> Filter for F
where
    F: Fn(&Value, &HashMap<String, Value>) -> Result<Value> + Send + Sync + 'static,
{
    fn filter(&self, value: &Value, args: &HashMap<String, Value>) -> Result<Value> {
        self(value, args)
    }
}

/// Register `f` as the function `name`.
pub fn register_function(tera: &mut Tera, name: &'static str, f: impl Function) {
    let safe = f.is_safe();
    let run = adapt_function(move |args: &HashMap<String, Value>| f.call(args));
    tera.register_function(name, move |kwargs: tera::Kwargs, state: &tera::State| {
        run(kwargs, state).map(|v| if safe { v.mark_safe() } else { v })
    });
}

/// Register `f` as the filter `name`.
pub fn register_filter(tera: &mut Tera, name: &'static str, f: impl Filter) {
    let safe = f.is_safe();
    let run = adapt_filter(move |v: &Value, args: &HashMap<String, Value>| f.filter(v, args));
    tera.register_filter(
        name,
        move |v: &tera::Value, kwargs: tera::Kwargs, state: &tera::State| {
            run(v, kwargs, state).map(|v| if safe { v.mark_safe() } else { v })
        },
    );
}

/// Tera 1 built-ins the bundled templates use that Tera 2 dropped, backed
/// by rustango's helpers where it has one.
pub(crate) fn register_tera1_filters(tera: &mut Tera) {
    tera.register_filter("urlencode", |s: &str, _: tera::Kwargs, _: &tera::State| {
        rustango::http::url_codec::url_encode(s)
    });
    // Not marked safe: autoescape still applies, as it did on Tera 1.
    tera.register_filter("json_encode", |v: &tera::Value, _: tera::Kwargs, _: &tera::State| {
        serde_json::to_string(v).map_err(tera::Error::message)
    });
    if let Some((name, f)) = rustango::templates::default_filters::FILTERS
        .iter()
        .find(|(name, _)| *name == "filesizeformat")
    {
        tera.register_filter(*name, adapt_filter(*f));
    }
}
