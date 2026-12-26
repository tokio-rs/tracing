#![cfg(all(feature = "fmt", feature = "json"))]

use tracing_core::{callsite::Callsite, field::Value, metadata::Kind};
use tracing_subscriber::{
    field::{MakeExt, MakeVisitor, VisitOutput},
    fmt::format::JsonVisitor,
};

fn record_rgb(mut visitor: impl VisitOutput<std::fmt::Result>) {
    let callsite = tracing::callsite!(name: "color", kind: Kind::EVENT, fields: rgb);
    let field = callsite.metadata().fields().field("rgb").unwrap();
    let rgb: &[u8] = &[16, 32, 255];
    rgb.record(&field, &mut visitor);
    visitor.finish().unwrap();
}

#[test]
fn debug_alt_preserves_json_bytes() {
    let mut buf = String::new();
    record_rgb(JsonVisitor::new.debug_alt().make_visitor(&mut buf));
    assert_eq!(buf, r#"{"rgb":[16,32,255]}"#);
}

#[test]
fn display_messages_preserves_json_bytes() {
    let mut buf = String::new();
    record_rgb(JsonVisitor::new.display_messages().make_visitor(&mut buf));
    assert_eq!(buf, r#"{"rgb":[16,32,255]}"#);
}
