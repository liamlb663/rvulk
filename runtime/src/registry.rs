use std::collections::HashSet;

use crate::gfx_test::GfxTest;

pub struct TestEntry(pub fn() -> Box<dyn GfxTest>);
inventory::collect!(TestEntry);

pub fn all_tests() -> Vec<Box<dyn GfxTest>> {
    inventory::iter::<TestEntry>().map(|e| (e.0)()).collect()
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
