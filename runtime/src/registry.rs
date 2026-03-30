use std::collections::HashSet;

use crate::gfx_test::GfxTest;
use crate::tests;

fn all_tests() -> Vec<Box<dyn GfxTest>> {
    vec![Box::new(tests::cornflower_blue::CornflowerBlue {})]
}

pub fn resolve_tests(names: Vec<String>) -> Vec<Box<dyn GfxTest>> {
    let mut available = all_tests();

    if names.is_empty() {
        return available;
    }

    let requested: HashSet<&str> = names.iter().map(String::as_str).collect();
    for name in &names {
        if !available.iter().any(|t| t.name() == name.as_str()) {
            eprintln!("warning: unknown test '{name}'");
        }
    }

    available.retain(|t| requested.contains(t.name()));
    available
}
