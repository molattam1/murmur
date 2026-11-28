use base64::{Engine, engine::general_purpose::STANDARD};
use counterfactual::intake::{Attachment, MAX_TEXT_BYTES, prepare};
use counterfactual::market::offline_profile;

#[test]
fn text_file_only_matches_typed_brief() {
    let idea = "A plant monitor for gardeners";
    let result = prepare(
        "",
        &[Attachment {
            name: "brief.MD".into(),
            data: STANDARD.encode(idea),
        }],
        false,
    )
    .unwrap();
    assert_eq!(result.title, offline_profile(idea).title);
}

#[test]
fn offline_mode_refuses_unread_media_or_empty_briefs() {
    assert!(prepare(" ", &[], false).is_err());
    let error = prepare(
        "Idea",
        &[Attachment {
            name: "demo.mp4".into(),
            data: STANDARD.encode("media"),
        }],
        false,
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("enable AI"));
}

#[test]
fn validate_files_and_limits_before_provider_use() {
    for (name, data) in [
        ("page.pdf", "b2s="),
        ("brief.txt", "*"),
        ("brief.txt", "/w=="),
        ("../brief.txt", "b2s="),
        ("brief.txt", ""),
    ] {
        assert!(
            prepare(
                "a",
                &[Attachment {
                    name: name.into(),
                    data: data.into()
                }],
                false
            )
            .is_err()
        );
    }
    let file = Attachment {
        name: "ok.md".into(),
        data: STANDARD.encode("ok"),
    };
    assert!(prepare("", &vec![file.clone(); 5], false).is_err());
    assert!(prepare(&"x".repeat(MAX_TEXT_BYTES), &[file], false).is_err());
    assert!(prepare(&"x".repeat(MAX_TEXT_BYTES + 1), &[], false).is_err());
}
