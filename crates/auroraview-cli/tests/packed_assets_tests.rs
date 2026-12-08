use auroraview_cli::packed::serve_packed_asset;
use auroraview_core::protocol::MemoryAssets;
use rstest::rstest;

#[rstest]
#[case("values 100%.json", "values%20100%25.json")]
#[case("nested/café.json", "nested/caf%C3%A9.json")]
#[case("literal%2F.json", "literal%252F.json")]
fn encoded_paths_resolve_to_the_exact_embedded_filename(#[case] name: &str, #[case] url: &str) {
    let mut assets = MemoryAssets::new();
    assets.insert(name.into(), b"{\"answer\":42}".to_vec());
    let response = serve_packed_asset(&assets, url);
    assert_eq!(response.status, 200);
    assert_eq!(response.data.as_ref(), b"{\"answer\":42}");
    assert!(response.mime_type.starts_with("application/json"));
}

#[rstest]
fn invalid_utf8_is_rejected_before_asset_lookup() {
    assert_eq!(
        serve_packed_asset(&MemoryAssets::new(), "%FF.json").status,
        400
    );
}
