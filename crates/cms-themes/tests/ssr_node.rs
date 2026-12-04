//! Needs Node and a built themes/storefront (`node themes-tooling/build.mjs themes/storefront`); skips otherwise.
use cms_themes::ssr::{DataQuery, NodeSsrEngine, SsrEngine, SsrRequest};
use serde_json::json;
use std::path::PathBuf;

#[tokio::test]
async fn renders_storefront_home_via_node_worker() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let theme = root.join("themes/storefront");
    if !theme.join("dist/server/Home.js").exists() {
        eprintln!("skipping: theme not built");
        return;
    }
    let eng = NodeSsrEngine::new(root.join("themes-tooling/ssr-worker.mjs"));
    let req = |data: serde_json::Value| SsrRequest {
        theme_dir: theme.clone(),
        page: "Home".into(),
        props: json!({}),
        ctx: json!({"fields": {"home.hero.title": "Hi from Rust"}, "data": data}),
    };
    let first = eng.render(req(json!({}))).await.unwrap();
    assert!(!first.misses.is_empty());
    let prod = json!({"id": "1", "slug": "a", "title": "Product A", "price": 1500, "stock": 5, "images": []});
    let mut data = serde_json::Map::new();
    for q in &first.misses {
        let v = match q.ty.as_deref() {
            Some("plugin:shop/products") => json!({"items": [prod], "total": 1}),
            _ => json!([]),
        };
        data.insert(q.key.clone(), v);
    }
    let second = eng.render(req(json!(data))).await.unwrap();
    assert!(second.misses.is_empty());
    assert!(second.body.contains("Hi from Rust") && second.body.contains("Product A") && second.body.contains("$15.00"));
}
