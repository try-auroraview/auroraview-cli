use auroraview_assets::{get_page_html, list_assets, Page};
use rstest::rstest;

#[ignore = "requires a Core checkout with assets-build output"]
#[rstest]
fn compiled_core_loading_assets_are_available() {
    let assets = list_assets();
    assert!(!assets.is_empty(), "Core assets were not embedded");
    assert!(
        assets
            .iter()
            .any(|path| path.starts_with("loading/") && path.ends_with(".js")),
        "compiled loading JavaScript was not embedded"
    );
    assert!(
        assets
            .iter()
            .any(|path| path.starts_with("assets/") && path.ends_with(".css")),
        "compiled loading CSS was not embedded"
    );

    let loading_html = get_page_html(Page::Loading).expect("loading HTML was not embedded");
    assert!(
        loading_html.contains("<script type=\"module\""),
        "loading HTML does not contain a module entry"
    );
}
